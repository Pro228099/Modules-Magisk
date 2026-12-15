package com.modulesmagisk;

import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;

import java.io.File;
import java.io.FileOutputStream;
import java.lang.reflect.Method;
import java.util.List;

/**
 * Dumps application icons as PNG files for the WebUI.
 * Run with: CLASSPATH=appicons.dex app_process /system/bin com.modulesmagisk.AppIcons <dir>
 */
public final class AppIcons {
    private static final int SIZE = 96;
    private static final int MATCH_DISABLED_COMPONENTS = 0x00000200;

    private AppIcons() {}

    public static void main(String[] args) {
        File dir = new File(args.length > 0 ? args[0] : "/data/adb/modules/modules_magisk/webroot/icons");
        if (!dir.exists() && !dir.mkdirs()) {
            return;
        }
        try {
            Class<?> activityThread = Class.forName("android.app.ActivityThread");
            Method systemMain = activityThread.getMethod("systemMain");
            Object thread = systemMain.invoke(null);
            Method getSystemContext = activityThread.getMethod("getSystemContext");
            Context context = (Context) getSystemContext.invoke(thread);
            PackageManager pm = context.getPackageManager();
            List<ApplicationInfo> apps = pm.getInstalledApplications(MATCH_DISABLED_COMPONENTS);
            for (ApplicationInfo app : apps) {
                String pkg = app.packageName;
                if (pkg == null || pkg.indexOf('/') >= 0) {
                    continue;
                }
                long updated = 0L;
                try {
                    PackageInfo info = pm.getPackageInfo(pkg, 0);
                    updated = info.lastUpdateTime;
                } catch (Throwable ignored) {
                    // Keep going with a zero timestamp.
                }
                File out = new File(dir, pkg + ".png");
                if (out.exists() && out.lastModified() >= updated) {
                    continue;
                }
                try {
                    Drawable icon = pm.getApplicationIcon(app);
                    Bitmap bitmap = Bitmap.createBitmap(SIZE, SIZE, Bitmap.Config.ARGB_8888);
                    Canvas canvas = new Canvas(bitmap);
                    icon.setBounds(0, 0, SIZE, SIZE);
                    icon.draw(canvas);
                    File tmp = File.createTempFile(pkg + ".", ".tmp", dir);
                    FileOutputStream stream = new FileOutputStream(tmp);
                    bitmap.compress(Bitmap.CompressFormat.PNG, 100, stream);
                    stream.close();
                    if (out.exists()) {
                        out.delete();
                    }
                    if (!tmp.renameTo(out)) {
                        tmp.delete();
                    }
                } catch (Throwable ignored) {
                    // The UI falls back to a letter avatar for this package.
                }
            }
        } catch (Throwable error) {
            System.err.println("appicons: " + error);
        }
        System.exit(0);
    }
}
