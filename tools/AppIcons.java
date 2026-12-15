package com.modulesmagisk;

import android.content.res.AssetManager;
import android.content.res.Configuration;
import android.content.res.Resources;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.util.DisplayMetrics;

import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlResourceParser;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStreamReader;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Dumps application icons as PNG files for the WebUI without hidden APIs.
 *
 * It asks pm for installed APK paths, reads android:icon from each manifest
 * with AssetManager, loads the drawable with Resources and writes a 96x96 PNG.
 * Run with: CLASSPATH=appicons.dex app_process /system/bin com.modulesmagisk.AppIcons <dir>
 */
public final class AppIcons {
    private static final int SIZE = 96;
    private static final int DENSITY = 320;

    private AppIcons() {}

    public static void main(String[] args) {
        File dir = new File(args.length > 0 ? args[0] : "/data/adb/modules/modules_magisk/webroot/icons");
        if (!dir.exists() && !dir.mkdirs()) {
            return;
        }
        Map<String, String> apks = new LinkedHashMap<>();
        readPackages(apks, false);
        readPackages(apks, true);
        DisplayMetrics metrics = new DisplayMetrics();
        metrics.densityDpi = DENSITY;
        Configuration config = new Configuration();
        config.densityDpi = DENSITY;
        int written = 0;
        int failures = 0;
        for (Map.Entry<String, String> entry : apks.entrySet()) {
            String pkg = entry.getKey();
            String apk = entry.getValue();
            File apkFile = new File(apk);
            File out = new File(dir, pkg + ".png");
            if (out.exists() && out.lastModified() >= apkFile.lastModified()) {
                continue;
            }
            AssetManager am = null;
            try {
                am = new AssetManager();
                if (am.addAssetPath(apk) == 0) {
                    if (failures++ < 5) System.err.println("appicons: " + pkg + ": addAssetPath failed");
                    continue;
                }
                int icon = iconRes(am);
                if (icon == 0) {
                    if (failures++ < 5) System.err.println("appicons: " + pkg + ": no icon resource");
                    continue;
                }
                Resources res = new Resources(am, metrics, config);
                Drawable drawable = res.getDrawable(icon, null);
                Bitmap bitmap = Bitmap.createBitmap(SIZE, SIZE, Bitmap.Config.ARGB_8888);
                Canvas canvas = new Canvas(bitmap);
                drawable.setBounds(0, 0, SIZE, SIZE);
                drawable.draw(canvas);
                File tmp = File.createTempFile(pkg + ".", ".tmp", dir);
                FileOutputStream stream = new FileOutputStream(tmp);
                bitmap.compress(Bitmap.CompressFormat.PNG, 100, stream);
                stream.close();
                if (out.exists()) {
                    out.delete();
                }
                if (!tmp.renameTo(out)) {
                    tmp.delete();
                } else {
                    written++;
                }
            } catch (Throwable error) {
                if (failures++ < 5) System.err.println("appicons: " + pkg + ": " + error);
            } finally {
                if (am != null) {
                    try { am.close(); } catch (Throwable ignored) {}
                }
            }
        }
        System.err.println("appicons: packages=" + apks.size() + " written=" + written + " failed=" + failures);
        System.exit(0);
    }

    private static void readPackages(Map<String, String> out, boolean disabled) {
        try {
            String[] cmd = disabled
                ? new String[]{"/system/bin/pm", "list", "packages", "-f", "-d"}
                : new String[]{"/system/bin/pm", "list", "packages", "-f"};
            Process process = Runtime.getRuntime().exec(cmd);
            BufferedReader reader = new BufferedReader(new InputStreamReader(process.getInputStream()));
            String line;
            while ((line = reader.readLine()) != null) {
                line = line.trim();
                if (!line.startsWith("package:")) {
                    continue;
                }
                String body = line.substring("package:".length());
                int eq = body.lastIndexOf('=');
                if (eq <= 0 || eq + 1 >= body.length()) {
                    continue;
                }
                String apk = body.substring(0, eq);
                String pkg = body.substring(eq + 1).trim();
                if (!pkg.isEmpty() && !apk.isEmpty()) {
                    out.put(pkg, apk);
                }
            }
            reader.close();
            process.waitFor();
        } catch (Throwable ignored) {
            // No pm output; the UI keeps letter avatars.
        }
    }

    private static int iconRes(AssetManager am) {
        XmlResourceParser parser = null;
        try {
            parser = am.openXmlResourceParser("AndroidManifest.xml");
            int event;
            int icon = 0;
            int round = 0;
            while ((event = parser.next()) != XmlPullParser.END_DOCUMENT) {
                if (event != XmlPullParser.START_TAG || !"application".equals(parser.getName())) {
                    continue;
                }
                for (int i = 0; i < parser.getAttributeCount(); i++) {
                    String name = parser.getAttributeName(i);
                    if ("icon".equals(name)) {
                        icon = parser.getAttributeResourceValue(i, 0);
                    } else if ("roundIcon".equals(name)) {
                        round = parser.getAttributeResourceValue(i, 0);
                    }
                }
                break;
            }
            return icon != 0 ? icon : round;
        } catch (Throwable ignored) {
            return 0;
        } finally {
            if (parser != null) {
                try { parser.close(); } catch (Throwable ignored) {}
            }
        }
    }
}
