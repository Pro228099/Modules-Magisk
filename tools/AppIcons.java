package com.modulesmagisk;

import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.util.DisplayMetrics;

import org.xmlpull.v1.XmlPullParser;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStreamReader;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Dumps application icons as PNG files for the WebUI.
 *
 * Only public SDK types are referenced at compile time. AssetManager and
 * XmlResourceParser are hidden from the SDK stub, so they are created and
 * called through reflection. The manifest is read with XmlPullParser /
 * AttributeSet (both public), and the drawable is loaded with Resources.
 *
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
        try {
            Class<?> amClass = Class.forName("android.content.res.AssetManager");
            Constructor<?> amCtor = amClass.getDeclaredConstructor();
            amCtor.setAccessible(true);
            Method addAssetPath = method(amClass, "addAssetPath", String.class);
            Method openXml = method(amClass, "openXmlResourceParser", String.class);
            Method closeAm = method(amClass, "close");
            Class<?> resClass = Class.forName("android.content.res.Resources");
            Constructor<?> resCtor = constructor(resClass, amClass, DisplayMetrics.class, Configuration.class);
            Method getDrawable = method(resClass, "getDrawable", int.class);

            for (Map.Entry<String, String> entry : apks.entrySet()) {
                String pkg = entry.getKey();
                String apk = entry.getValue();
                File apkFile = new File(apk);
                File out = new File(dir, pkg + ".png");
                if (out.exists() && out.lastModified() >= apkFile.lastModified()) {
                    continue;
                }
                Object am = null;
                Object parser = null;
                try {
                    am = amCtor.newInstance();
                    int cookie = ((Integer) addAssetPath.invoke(am, apk)).intValue();
                    if (cookie == 0) {
                        if (failures++ < 5) System.err.println("appicons: " + pkg + ": addAssetPath failed");
                        continue;
                    }
                    parser = openXml.invoke(am, "AndroidManifest.xml");
                    int icon = iconRes(parser);
                    if (icon == 0) {
                        if (failures++ < 5) System.err.println("appicons: " + pkg + ": no icon resource");
                        continue;
                    }
                    Object resources = resCtor.newInstance(am, metrics, config);
                    Drawable drawable = (Drawable) getDrawable.invoke(resources, Integer.valueOf(icon));
                    Bitmap bitmap = Bitmap.createBitmap(SIZE, SIZE, Bitmap.Config.ARGB_8888);
                    Canvas canvas = new Canvas(bitmap);
                    drawable.setBounds(0, 0, SIZE, SIZE);
                    drawable.draw(canvas);
                    File tmp = File.createTempFile(pkg + ".", ".tmp", dir);
                    FileOutputStream stream = new FileOutputStream(tmp);
                    try {
                        bitmap.compress(Bitmap.CompressFormat.PNG, 100, stream);
                    } finally {
                        stream.close();
                    }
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
                    if (parser instanceof AutoCloseable) {
                        try { ((AutoCloseable) parser).close(); } catch (Throwable ignored) {}
                    }
                    if (am != null) {
                        try { closeAm.invoke(am); } catch (Throwable ignored) {}
                    }
                }
            }
        } catch (Throwable error) {
            System.err.println("appicons: setup failed: " + error);
        }
        System.err.println("appicons: packages=" + apks.size() + " written=" + written + " failed=" + failures);
        System.exit(0);
    }

    private static Method method(Class<?> cls, String name, Class<?>... types) throws Exception {
        try {
            return cls.getMethod(name, types);
        } catch (NoSuchMethodException ignored) {
            Method method = cls.getDeclaredMethod(name, types);
            method.setAccessible(true);
            return method;
        }
    }

    private static Constructor<?> constructor(Class<?> cls, Class<?>... types) throws Exception {
        try {
            return cls.getConstructor(types);
        } catch (NoSuchMethodException ignored) {
            Constructor<?> ctor = cls.getDeclaredConstructor(types);
            ctor.setAccessible(true);
            return ctor;
        }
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

    private static int iconRes(Object parser) {
        try {
            XmlPullParser pull = (XmlPullParser) parser;
            AttributeSet attrs = (AttributeSet) parser;
            int event;
            int icon = 0;
            int round = 0;
            while ((event = pull.next()) != XmlPullParser.END_DOCUMENT) {
                if (event != XmlPullParser.START_TAG || !"application".equals(pull.getName())) {
                    continue;
                }
                for (int i = 0; i < attrs.getAttributeCount(); i++) {
                    String name = attrs.getAttributeName(i);
                    if ("icon".equals(name)) {
                        icon = attrs.getAttributeResourceValue(i, 0);
                    } else if ("roundIcon".equals(name)) {
                        round = attrs.getAttributeResourceValue(i, 0);
                    }
                }
                break;
            }
            return icon != 0 ? icon : round;
        } catch (Throwable ignored) {
            return 0;
        }
    }
}
