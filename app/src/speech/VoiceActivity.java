package com.dsoyet.physics.plus;

import android.Manifest;
import android.app.NativeActivity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import java.util.ArrayList;
import java.util.concurrent.atomic.AtomicReference;

// Enhanced package only. Only a platform on-device recognizer is accepted.
// UI thread owns the recognizer. XR thread only posts commands and polls.
public final class VoiceActivity extends NativeActivity {
    private final Handler ui = new Handler(Looper.getMainLooper());
    private final AtomicReference<String> pending = new AtomicReference<>("");
    private SpeechRecognizer active;
    private boolean asked;
    private volatile boolean held;

    public String voice(int command) {
        if (command == 0) return pending.getAndSet("");
        held = command == 1;
        if (command != 2) pending.set("");
        ui.post(() -> {
            try {
                if (command == 1 && held) begin();
                if (command == 2 && active != null) active.stopListening();
                if (command == 3) close();
            } catch (RuntimeException failed) {
                close();
                pending.set("!系统语音不可用，继续文字实验");
            }
        });
        return "";
    }

    private void begin() {
        close();
        if (Build.VERSION.SDK_INT < 31 || !SpeechRecognizer.isOnDeviceRecognitionAvailable(this)) {
            pending.set("!缺少本机语音服务，请使用文本");
            return;
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            if (!asked) {
                asked = true;
                requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, 401);
            }
            pending.set("!需麦克风许可，授权后请重新按住");
            return;
        }
        if (!held || !hasWindowFocus() || isFinishing()) {
            pending.set("!请保持按住，失焦时自动取消");
            return;
        }
        final SpeechRecognizer sr = SpeechRecognizer.createOnDeviceSpeechRecognizer(this);
        active = sr;
        sr.setRecognitionListener(new RecognitionListener() {
            private void finish(String msg) {
                if (active != sr) return;
                close();
                pending.set(msg);
            }
            public void onResults(Bundle data) {
                ArrayList<String> choices = data.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
                if (choices == null || choices.isEmpty()) finish("!没有识别到问题");
                else finish("+" + String.join("\n", choices));
            }
            public void onError(int code) { finish("!识别失败，可改用文字"); }
            public void onReadyForSpeech(Bundle data) {}
            public void onBeginningOfSpeech() {}
            public void onEndOfSpeech() {}
            public void onRmsChanged(float v) {}
            public void onEvent(int type, Bundle data) {}
            public void onBufferReceived(byte[] data) {}
            public void onPartialResults(Bundle data) {}
        });
        Intent request = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
        request.putExtra(RecognizerIntent.EXTRA_LANGUAGE, "zh-CN");
        request.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
        request.putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 4);
        request.putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true);
        sr.startListening(request);
        ui.postDelayed(() -> {
            if (active == sr) {
                close();
                pending.set("!录入已超时");
            }
        }, 12000);
    }

    private void close() {
        SpeechRecognizer old = active;
        active = null;
        if (old != null) {
            try { old.cancel(); } catch (RuntimeException ignored) {}
            try { old.destroy(); } catch (RuntimeException ignored) {}
        }
    }

    @Override protected void onPause() {
        held = false;
        close();
        pending.set("");
        super.onPause();
    }
    @Override public void onWindowFocusChanged(boolean focused) {
        if (!focused) {
            held = false;
            close();
            pending.set("");
        }
        super.onWindowFocusChanged(focused);
    }
}
