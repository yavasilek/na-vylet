package com.yavasilek.navylet;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInstaller;
import android.os.Build;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.ref.WeakReference;
import java.util.concurrent.atomic.AtomicBoolean;
import org.json.JSONObject;

/**
 * Non-exported receiver addressed by a single explicit mutable PendingIntent.
 * The operation survives process death, but never stores a system Intent or Activity.
 */
public final class InstallReceiver extends BroadcastReceiver {
    private static final String ACTION = "com.yavasilek.navylet.SESSION_RESULT";
    private static final String RETRY = "Вернитесь в раздел «Родителям» и повторите установку.";
    private static final AtomicBoolean copying = new AtomicBoolean();
    private static volatile WeakReference<MainActivity> foreground = new WeakReference<>(null);

    static void setVisible(MainActivity activity) { foreground = new WeakReference<>(activity); }
    static void clearVisible(MainActivity activity) {
        if (foreground.get() == activity) foreground.clear();
    }
    static MainActivity visible() {
        MainActivity activity = foreground.get();
        return activity == null || activity.isFinishing() || activity.isDestroyed() ? null : activity;
    }

    private static SharedPreferences record(Context app) {
        return app.getSharedPreferences("install-session", Context.MODE_PRIVATE);
    }

    static String begin(Context app, JSONObject args) throws Exception {
        if (!copying.compareAndSet(false, true)) return "!Другая установка уже выполняется.";
        try {
            SharedPreferences state = record(app);
            if (state.contains("session")) return "!Сначала проверьте текущую установку.";
            if (visible() == null) return "!" + RETRY;
            File apk = Packages.privateApk(app, args.getString("path"));
            long length = args.getLong("size");
            long expected = args.getLong("code");
            long from = Packages.code(Packages.installed(app));
            if (length <= 0 || length != apk.length() || expected <= from
                    || !app.getPackageName().equals(args.getString("package"))) {
                return SessionGuard.INVALID;
            }
            PackageInstaller installer = app.getPackageManager().getPackageInstaller();
            PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(
                    PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            params.setAppPackageName(app.getPackageName());
            params.setSize(length);
            if (Build.VERSION.SDK_INT >= 31) {
                params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED);
            }
            int id = installer.createSession(params);
            boolean committed = false;
            try (PackageInstaller.Session session = installer.openSession(id)) {
                String op = args.getString("op");
                if (!state.edit().clear().putInt("session", id).putString("op", op)
                        .putLong("from", from).putLong("expected", expected)
                        .putLong("created", System.currentTimeMillis()).commit()) throw new IOException();
                // Re-hash precisely the bytes passed to Android, including on deferred installs.
                try (FileInputStream input = new FileInputStream(apk);
                     OutputStream target = session.openWrite("base.apk", 0, length)) {
                    if (!SessionGuard.copy(input, target, length, args.getString("sha"))) {
                        return SessionGuard.INVALID;
                    }
                    session.fsync(target);
                }
                if (visible() == null) return "!" + RETRY;
                Intent result = new Intent(app, InstallReceiver.class).setAction(ACTION).putExtra("op", op);
                int flags = PendingIntent.FLAG_UPDATE_CURRENT;
                if (Build.VERSION.SDK_INT >= 31) flags |= PendingIntent.FLAG_MUTABLE;
                PendingIntent callback = PendingIntent.getBroadcast(app, id, result, flags);
                if (!state.edit().putBoolean("submitted", true).commit()) throw new IOException();
                session.commit(callback.getIntentSender());
                committed = true;
                return "ok";
            } finally {
                if (!committed && abandon(installer, id)) state.edit().clear().apply();
            }
        } finally {
            copying.set(false);
        }
    }

    private static boolean abandon(PackageInstaller installer, int id) {
        try {
            if (installer.getSessionInfo(id) != null) installer.abandonSession(id);
            return true;
        } catch (RuntimeException busy) {
            return false;
        }
    }

    @Override public void onReceive(Context app, Intent intent) {
        if (intent == null || !ACTION.equals(intent.getAction())
                || !intent.hasExtra(PackageInstaller.EXTRA_STATUS)) return;
        SharedPreferences state = record(app);
        int id = intent.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1);
        if (!SessionGuard.matches(id, intent.getStringExtra("op"), state.getInt("session", -1),
                state.getString("op", ""))
                || state.contains("failure") || state.getBoolean("success", false)) return;
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            if (state.getBoolean("prompted", false)) return;
            Intent prompt = Build.VERSION.SDK_INT >= 33
                    ? intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent.class)
                    : intent.getParcelableExtra(Intent.EXTRA_INTENT);
            MainActivity activity = visible();
            if (activity != null && prompt != null) {
                try {
                    activity.startActivity(prompt);
                    state.edit().putBoolean("prompted", true).apply();
                    return;
                } catch (RuntimeException ignored) {
                    // Cannot launch confirmation. Never try a background launch or a different installer.
                }
            }
            if (abandon(app.getPackageManager().getPackageInstaller(), id)) {
                state.edit().putString("failure", RETRY).apply();
            } else {
                state.edit().putBoolean("cancel", true).apply();
            }
        } else if (status == PackageInstaller.STATUS_SUCCESS) {
            state.edit().putBoolean("success", true).apply();
        } else {
            state.edit().putString("failure", message(status)).apply();
        }
    }

    private static String message(int status) {
        switch (status) {
            case PackageInstaller.STATUS_FAILURE_ABORTED: return "Установка отменена.";
            case PackageInstaller.STATUS_FAILURE_BLOCKED: return "Android запретил установку.";
            case PackageInstaller.STATUS_FAILURE_INVALID: return "Пакет повреждён или неверно подписан.";
            case PackageInstaller.STATUS_FAILURE_CONFLICT: return "Версия или подпись не совпадает.";
            case PackageInstaller.STATUS_FAILURE_STORAGE: return "Для установки не хватает места.";
            case PackageInstaller.STATUS_FAILURE_INCOMPATIBLE: return "Обновление несовместимо с устройством.";
            case PackageInstaller.STATUS_FAILURE_TIMEOUT: return "Время ожидания установки истекло.";
            default: return "Установка не выполнена. Проверьте ограничения Android.";
        }
    }

    static String status(Context app) throws Exception {
        if (copying.get()) return "pending";
        SharedPreferences state = record(app);
        int id = state.getInt("session", -1);
        if (id < 0) return "none";
        long installed = Packages.code(Packages.installed(app));
        long expected = state.getLong("expected", -1);
        long original = state.getLong("from", -1);
        String result;
        if (SessionGuard.installed(installed, expected, original)) {
            result = "installed";
        } else if (state.contains("failure")) {
            result = state.getString("failure", RETRY);
        } else {
            PackageInstaller installer = app.getPackageManager().getPackageInstaller();
            PackageInstaller.SessionInfo info = installer.getSessionInfo(id);
            long elapsed = System.currentTimeMillis() - state.getLong("created", 0);
            boolean expired = elapsed < 0 || elapsed > 24 * 60 * 60 * 1000L;
            if (info != null) {
                boolean interrupted = !state.getBoolean("submitted", false) || !info.isSealed();
                if (!interrupted && !expired && !state.getBoolean("cancel", false)) return "pending";
                if (!abandon(installer, id)) return "pending";
            }
            result = RETRY;
        }
        state.edit().clear().apply();
        return result;
    }
}
