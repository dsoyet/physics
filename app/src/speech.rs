//! Enhanced variant only. Java owns a short lived on-device recognizer.
//! This side never receives audio and only holds editable text in memory.
use protocol::Input;

#[cfg(target_os = "android")]
thread_local! {
 static APP:std::cell::RefCell<Option<xr_runtime::AndroidApp>>=const{std::cell::RefCell::new(None)};
}
#[cfg(target_os = "android")]
pub(crate) fn init(app: xr_runtime::AndroidApp) {
    APP.set(Some(app));
}
#[cfg(target_os = "android")]
fn voice(command: i32) -> String {
    use jni::{
        JValue, JavaVM, jni_sig, jni_str,
        objects::{JObject, JString},
    };
    APP.with_borrow(|slot| {
        let Some(app) = slot else {
            return "!语音服务未启动".into();
        };
        // Same NativeActivity and render thread lifetime as the platform bridge.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
        let raw = app.activity_as_ptr().cast();
        vm.attach_current_thread(|env| -> jni::errors::Result<String> {
            let activity = unsafe { env.as_cast_raw::<JObject>(&raw)? };
            let out = env
                .call_method(
                    activity,
                    jni_str!("voice"),
                    jni_sig!("(I)Ljava/lang/String;"),
                    &[JValue::Int(command)],
                )?
                .l()?;
            env.cast_local::<JString>(out)?.try_to_string(env)
        })
        .unwrap_or_else(|_| "!无法打开本机识别，请用文本".into())
    })
}
#[cfg(not(target_os = "android"))]
fn voice(_: i32) -> String {
    "!当前平台无头显语音设备".into()
}

#[derive(Default)]
pub(crate) struct Dictation {
    hand: Option<usize>,
    waiting: bool,
    alternatives: Vec<String>,
    selected: usize,
}
impl Dictation {
    pub fn start(&mut self, side: usize) -> String {
        self.cancel();
        let status = voice(1);
        if !status.is_empty() {
            return status;
        }
        self.hand = Some(side);
        self.waiting = true;
        "按住扳机说话。松开发送至本机识别，次键取消。".into()
    }
    fn cancel(&mut self) {
        if self.waiting {
            voice(3);
        }
        self.alternatives.clear();
        self.selected = 0;
        self.hand = None;
        self.waiting = false;
    }
    fn caption(&self) -> String {
        match self.alternatives.get(self.selected) {
            Some(q) => format!(
                "待确认 {} / {}。{}。可选其他候选或重新录入。",
                self.selected + 1,
                self.alternatives.len(),
                q
            ),
            None => "暂无转写，使用本地问题卡或按住说话".into(),
        }
    }
    pub fn edit(&mut self) -> String {
        self.selected = (self.selected + 1) % self.alternatives.len().max(1);
        self.caption()
    }
    pub fn take(&mut self) -> Option<String> {
        let q = self.alternatives.get(self.selected)?.clone();
        self.cancel();
        Some(q)
    }
    fn accept(&mut self, msg: &str) -> String {
        self.waiting = false;
        self.hand = None;
        let Some(data) = msg.strip_prefix('+') else {
            return msg.trim_start_matches('!').into();
        };
        self.alternatives = data
            .lines()
            .take(4)
            .map(|q| {
                q.chars()
                    .filter(|x| !x.is_control())
                    .take(100)
                    .collect::<String>()
            })
            .filter(|q| !q.trim().is_empty())
            .collect();
        self.selected = 0;
        self.caption()
    }
    pub fn update(&mut self, input: &Input, active: bool) -> Option<String> {
        if !active
            || !input.focused
            || input.interrupted
            || input.recenter
            || input.hands.iter().any(|h| h.secondary)
        {
            let pending = self.waiting;
            self.cancel();
            return pending.then(|| "已取消语音录入".into());
        }
        if !self.waiting {
            return None;
        }
        if let Some(i) = self.hand {
            let h = input.hands[i];
            if h.aim.is_none() {
                self.cancel();
                return Some("追踪中断，已取消".into());
            }
            if h.trigger < 0.32 {
                self.hand = None;
                voice(2);
            }
        }
        let msg = voice(0);
        if msg.is_empty() {
            None
        } else {
            Some(self.accept(&msg))
        }
    }
}
impl Drop for Dictation {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
#[test]
fn transcription_is_reviewable_and_revocable() {
    let mut d = Dictation::default();
    assert!(d.accept("!拒绝").contains("拒绝"));
    assert!(d.take().is_none());
    d.accept("+半个周期\n完整周期");
    assert!(d.edit().contains("完整周期"));
    assert_eq!(d.take().as_deref(), Some("完整周期"));
    assert!(d.take().is_none());
    d.accept("+取消这次提问");
    d.update(&Input::default(), true);
    assert!(d.take().is_none());
}
