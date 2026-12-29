package com.yavasilek.navylet;

import android.app.Application;
import android.content.Intent;
import android.graphics.Rect;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.UserManager;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.provider.Settings;
import android.view.View;
import android.widget.Toast;
import androidx.activity.OnBackPressedCallback;
import androidx.core.content.ContextCompat;
import androidx.core.graphics.Insets;
import androidx.core.util.Consumer;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;
import androidx.window.java.layout.WindowInfoTrackerCallbackAdapter;
import androidx.window.layout.DisplayFeature;
import androidx.window.layout.FoldingFeature;
import androidx.window.layout.WindowInfoTracker;
import androidx.window.layout.WindowLayoutInfo;
import com.google.androidgamesdk.GameActivity;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import org.json.JSONObject;

/** Only the Android API boundary. Navigation, update protocol and decisions live in Rust. */
public final class MainActivity extends GameActivity {
    private static native void nativeBind();
    private static native void nativeBack();
    private static native void nativeInsets(int left, int top, int right, int bottom);
    private static volatile Application app;
    // A notification shade may pause a still-visible activity. This flag
    // only gates the first foreground-service launch, never the transfer.
    private static volatile boolean started;
    private static volatile Boolean returnedFromSettings;
    private static boolean requestedSettings;
    private Insets systemInsets = Insets.NONE;
    private Rect hinge;
    private WindowInfoTrackerCallbackAdapter folds;
    private final Consumer<WindowLayoutInfo> onLayout = this::layoutChanged;

    static {
        System.loadLibrary("game_android");
        nativeBind();
    }

    @Override protected void onCreate(Bundle state) {
        app = getApplication();
        super.onCreate(state);
        getOnBackPressedDispatcher().addCallback(this, new OnBackPressedCallback(true) {
            @Override public void handleOnBackPressed() { nativeBack(); }
        });
        WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
        WindowInsetsControllerCompat controller =
            WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
        controller.setSystemBarsBehavior(WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
        controller.hide(WindowInsetsCompat.Type.systemBars());
        folds = new WindowInfoTrackerCallbackAdapter(WindowInfoTracker.getOrCreate(this));
    }

    @Override protected void onStart() {
        super.onStart();
        started = true;
        folds.addWindowLayoutInfoListener(this, ContextCompat.getMainExecutor(this), onLayout);
    }

    @Override protected void onStop() {
        started = false;
        folds.removeWindowLayoutInfoListener(onLayout);
        super.onStop();
    }

    @Override protected void onDestroy() {
        super.onDestroy();
        // GameActivity has joined android_main. Bevy's AndroidApp and the winit
        // event loop are process-wide singletons and cannot be created twice.
        // Retire this runtime only on a final finish, never on pause or stop.
        if (isFinishing()) {
            System.exit(0);
        }
    }

    private void layoutChanged(WindowLayoutInfo layout) {
        hinge = null;
        for (DisplayFeature feature : layout.getDisplayFeatures()) {
            if (feature instanceof FoldingFeature fold && (fold.isSeparating()
                    || fold.getOcclusionType() == FoldingFeature.OcclusionType.FULL)) {
                hinge = fold.getBounds();
                break;
            }
        }
        publishInsets();
    }

    private void publishInsets() {
        View root = getWindow().getDecorView();
        int width = root.getWidth(), height = root.getHeight();
        int l = systemInsets.left, t = systemInsets.top, r = systemInsets.right, b = systemInsets.bottom;
        if (hinge != null && width > 0 && height > 0) {
            if (hinge.height() > hinge.width() && hinge.left > 0 && hinge.right < width) {
                if (hinge.left - l >= width - r - hinge.right) r = width - hinge.left;
                else l = hinge.right;
            } else if (hinge.width() > hinge.height() && hinge.top > 0 && hinge.bottom < height) {
                if (hinge.top - t >= height - b - hinge.bottom) b = height - hinge.top;
                else t = hinge.bottom;
            }
        }
        nativeInsets(l, t, r, b);
    }

    @Override public WindowInsetsCompat onApplyWindowInsets(View view, WindowInsetsCompat insets) {
        systemInsets = insets.getInsets(WindowInsetsCompat.Type.displayCutout()
                | WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.mandatorySystemGestures());
        publishInsets();
        return super.onApplyWindowInsets(view, insets);
    }

    @Override protected void onResume() {
        super.onResume();
        InstallReceiver.setVisible(this);
        if (requestedSettings) {
            requestedSettings = false;
            try { returnedFromSettings = canInstall(); }
            catch (SecurityException ignored) { returnedFromSettings = false; }
        }
    }

    @Override protected void onPause() {
        InstallReceiver.clearVisible(this);
        super.onPause();
    }

    private static boolean canInstall() {
        UserManager user = app.getSystemService(UserManager.class);
        if (user == null || user.hasUserRestriction(UserManager.DISALLOW_INSTALL_APPS)
                || user.hasUserRestriction(UserManager.DISALLOW_INSTALL_UNKNOWN_SOURCES)
                || (Build.VERSION.SDK_INT >= 29
                    && user.hasUserRestriction(UserManager.DISALLOW_INSTALL_UNKNOWN_SOURCES_GLOBALLY))) {
            throw new SecurityException();
        }
        return app.getPackageManager().canRequestPackageInstalls();
    }

    private static String settings() throws Exception {
        MainActivity activity = InstallReceiver.visible();
        if (activity == null) return "!Сначала вернитесь в игру.";
        FutureTask<String> task = new FutureTask<>(() -> {
            if (activity != InstallReceiver.visible()) return "!Окно игры закрыто.";
            if (canInstall()) return "ok";
            Intent intent = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.fromParts("package", app.getPackageName(), null));
            try {
                activity.startActivity(intent);
                requestedSettings = true;
                return "ok";
            } catch (RuntimeException denied) {
                return "!Настройки установки недоступны на этом устройстве.";
            }
        });
        activity.runOnUiThread(task);
        try { return task.get(5, TimeUnit.SECONDS); }
        finally { task.cancel(false); }
    }

    private static void notificationSettings() {
        MainActivity activity = InstallReceiver.visible();
        if (activity == null) return;
        activity.runOnUiThread(() -> {
            if (activity != InstallReceiver.visible() || !activity.hasWindowFocus()) return;
            Intent intent = new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_APP_PACKAGE, activity.getPackageName());
            try {
                activity.startActivity(intent);
            } catch (RuntimeException unavailable) {
                Toast.makeText(activity, R.string.download_settings_unavailable, Toast.LENGTH_SHORT).show();
            }
        });
    }

    // All calls involving packages/files are made on the updater's worker.
    static String bridge(String request) {
        try {
            JSONObject args = new JSONObject(request);
            switch (args.getString("cmd")) {
                case "files": return app.getFilesDir().getAbsolutePath();
                case "vibrate":
                    Vibrator vibrator = app.getSystemService(Vibrator.class);
                    if (vibrator != null && vibrator.hasVibrator()) {
                        vibrator.vibrate(VibrationEffect.createOneShot(26, VibrationEffect.DEFAULT_AMPLITUDE));
                    }
                    return "ok";
                case "device": return Packages.device(app).toString();
                case "inspect": return Packages.inspect(app, args.getString("path")).toString();
                case "download_progress":
                    DownloadService.progress(app, Long.parseUnsignedLong(args.getString("op")),
                            args.getLong("done"), args.getLong("total"), started);
                    return "ok";
                case "download_finished":
                    DownloadService.finished(Long.parseUnsignedLong(args.getString("op")));
                    return "ok";
                case "notification_settings":
                    notificationSettings();
                    return "ok";
                case "permission":
                    Boolean afterSettings = returnedFromSettings;
                    returnedFromSettings = null;
                    return Boolean.toString(!Boolean.FALSE.equals(afterSettings) && canInstall());
                case "settings": return settings();
                case "install":
                    if (!canInstall()) return "!Установка из этого источника запрещена.";
                    return InstallReceiver.begin(app, args);
                case "status": return InstallReceiver.status(app);
                default: return "!Неизвестная команда.";
            }
        } catch (SecurityException denied) {
            return "!Android запретил установку. Проверьте ограничения устройства.";
        } catch (Exception failure) {
            return "!Не удалось завершить операцию Android. Вернитесь в игру и повторите позже.";
        }
    }
}
