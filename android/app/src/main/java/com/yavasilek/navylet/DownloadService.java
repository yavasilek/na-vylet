package com.yavasilek.navylet;

import android.Manifest;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.SystemClock;

/**
 * Keeps the updater's process in the foreground for a user-requested transfer.
 * No network, file access or installation happens here. Android receives no
 * APK path, URL or instructions to recreate a download after process death.
 */
public final class DownloadService extends Service {
    private static final String CHANNEL = "game_updates";
    private static final int NOTIFICATION = 1701;
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static final DownloadState STATE = new DownloadState();

    // Accessed on the main looper only, including the queued JNI callbacks.
    private static DownloadService running;
    private int latestStart;
    private long operation;

    static void progress(Context app, long id, long done, long total, boolean visible) {
        switch (STATE.progress(id, done, total, visible, SystemClock.elapsedRealtime())) {
            case START:
                // Initiate synchronously while the activity is still visible.
                // If Android declines, Rust can still finish in the open app.
                try {
                    Intent intent = new Intent(app, DownloadService.class);
                    if (app.startForegroundService(intent) == null) finished(id);
                } catch (RuntimeException denied) {
                    finished(id);
                }
                break;
            case REFRESH:
                MAIN.post(() -> {
                    if (running != null && running.operation == id) running.refresh();
                });
                break;
            case NONE:
                break;
        }
    }

    static void finished(long id) {
        if (STATE.finish(id)) {
            MAIN.post(() -> {
                // A new operation may have overtaken the posted stop.
                if (running != null && STATE.active() == 0) running.close();
            });
        }
    }

    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        running = this;
        latestStart = startId;
        // Intents only wake this service. The worker owns the current ID
        // and progress, including when it finishes before Android starts us.
        operation = STATE.active();
        try {
            NotificationChannel channel = new NotificationChannel(CHANNEL,
                    getString(R.string.download_channel), NotificationManager.IMPORTANCE_LOW);
            channel.setShowBadge(false);
            channel.setSound(null, null);
            channel.enableVibration(false);
            getSystemService(NotificationManager.class).createNotificationChannel(channel);
            Notification notice = notification(STATE.percent(operation));
            // Respect the promotion deadline even after an immediate cancel.
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(NOTIFICATION, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
            } else {
                startForeground(NOTIFICATION, notice);
            }
        } catch (RuntimeException denied) {
            STATE.finish(operation);
        }
        if (STATE.active() == 0) close();
        return START_NOT_STICKY;
    }

    private Notification notification(int percent) {
        Intent open = new Intent(this, MainActivity.class).setAction(Intent.ACTION_MAIN)
                .addCategory(Intent.CATEGORY_LAUNCHER)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        PendingIntent back = PendingIntent.getActivity(this, NOTIFICATION, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Builder builder = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_download)
                .setContentIntent(back)
                .setCategory(Notification.CATEGORY_PROGRESS)
                .setOngoing(true)
                .setShowWhen(false)
                .setOnlyAlertOnce(true)
                .setContentTitle(getString(percent == 100 ? R.string.download_verify : R.string.download_title))
                .setContentText(percent < 0 || percent == 100 ? getString(R.string.download_return)
                        : getString(R.string.download_progress, percent))
                .setProgress(100, Math.max(0, percent), percent < 0 || percent == 100);
        if (Build.VERSION.SDK_INT >= 31) {
            builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        }
        return builder.build();
    }

    private void refresh() {
        int percent = STATE.percent(operation);
        if (percent < 0) return;
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) return;
        try {
            getSystemService(NotificationManager.class).notify(NOTIFICATION, notification(percent));
        } catch (RuntimeException unavailable) {
            // A disabled channel must never interrupt the worker.
        }
    }

    private void close() {
        // stopSelfResult also protects a newer start pending in ActivityManager.
        if (running == this && stopSelfResult(latestStart)) {
            running = null;
            stopForeground(STOP_FOREGROUND_REMOVE);
        }
    }

    @Override public void onTimeout(int startId, int foregroundServiceType) {
        if (running == this && startId == latestStart) {
            STATE.finish(operation);
            close();
        }
    }

    @Override public void onDestroy() {
        if (running == this) running = null;
        super.onDestroy();
    }

    @Override public IBinder onBind(Intent intent) { return null; }
}
