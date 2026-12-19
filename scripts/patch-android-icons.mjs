import {
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { TELEGRAM_LOGO_PATHS } from './telegramLogoPath.mjs';
import { formatBuildNumber, formatDisplayVersion } from './version.mjs';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ANDROID_DIR = join(REPO_ROOT, 'tauri', 'gen', 'android');
const MAIN_DIR = join(ANDROID_DIR, 'app', 'src', 'main');
const MANIFEST_PATH = join(MAIN_DIR, 'AndroidManifest.xml');
const RES_DIR = join(MAIN_DIR, 'res');
const PROGUARD_PATH = join(ANDROID_DIR, 'app', 'proguard-rules.pro');
const BUILD_GRADLE_PATH = join(ANDROID_DIR, 'app', 'build.gradle.kts');
const ICON_VARIANTS_PATH = join(REPO_ROOT, 'src', 'morow', 'iconVariants.json');
const PACKAGE_JSON_PATH = join(REPO_ROOT, 'package.json');

const ICON_VARIANTS = JSON.parse(readFileSync(ICON_VARIANTS_PATH, 'utf8'));
const { version: PACKAGE_VERSION } = JSON.parse(readFileSync(PACKAGE_JSON_PATH, 'utf8'));
const DEFAULT_ICON = 'morow';
const ICONS = ICON_VARIANTS.map((variant) => ({
  ...variant,
  alias: `Icon${variant.id.charAt(0).toUpperCase()}${variant.id.slice(1)}`,
  enabled: variant.id === DEFAULT_ICON,
}));
const JS_INTERFACE_MARKER = 'webView.addJavascriptInterface(IconSwitcher(this), "MorowAndroid")';
const SAFE_AREA_MARKER = 'IconSwitcher.updateSafeArea';
const IME_MARKER = 'adjustWebViewForIme';
const ACTIVITY_PATTERN = /<activity(?=\s)(?=[^>]*android:name="(?:[^"]*\.)?MainActivity")[^>]*>[\s\S]*?<\/activity>/;
const ALIAS_PATTERN = /\n\n[ \t]*<activity-alias(?=[^>]*android:name="\.Icon[^"]*")[^>]*>[\s\S]*?<\/activity-alias>/g;
const KOTLIN_IMPORTS = [
  'android.graphics.Color',
  'android.os.Build',
  'android.view.ViewGroup',
  'android.view.WindowInsets',
  'android.view.WindowManager',
  'android.webkit.WebView',
];

function fail(message) {
  throw new Error(message);
}

function readRequired(path, hint) {
  if (!existsSync(path)) {
    fail(`Missing ${path}${hint ? ` (${hint})` : ''}`);
  }
  return readFileSync(path, 'utf8');
}

function writeFile(path, content) {
  mkdirSync(dirname(path), { recursive: true });
  if (!existsSync(path) || readFileSync(path, 'utf8') !== content) {
    writeFileSync(path, content);
  }
}

function findMainActivityFile() {
  const javaDir = join(MAIN_DIR, 'java');
  if (!existsSync(javaDir)) {
    fail(`Missing Android source directory ${javaDir}`);
  }

  const matches = [];
  const walk = (dir) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) {
        if (entry.name !== 'generated' && entry.name !== 'build') {
          walk(path);
        }
      } else if (entry.name === 'MainActivity.kt') {
        matches.push(path);
      }
    }
  };
  walk(javaDir);

  if (matches.length !== 1) {
    fail(`Expected exactly one MainActivity.kt under ${javaDir}, found ${matches.length}`);
  }
  return matches[0];
}

function aliasBlock({ id, alias, enabled }) {
  return `        <activity-alias
            android:name=".${alias}"
            android:targetActivity=".MainActivity"
            android:enabled="${enabled ? 'true' : 'false'}"
            android:exported="true"
            android:icon="@mipmap/ic_launcher_${id}"
            android:roundIcon="@mipmap/ic_launcher_${id}"
            android:label="@string/app_name">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
                <category android:name="android.intent.category.LEANBACK_LAUNCHER" />
            </intent-filter>
        </activity-alias>`;
}

function patchManifest(manifest) {
  const hadAliases = ICONS.some(({ alias }) => manifest.includes(`android:name=".${alias}"`));
  let updated = manifest.replace(ALIAS_PATTERN, '');
  updated = updated.replace(
    'android:icon="@mipmap/ic_launcher"',
    `android:icon="@mipmap/ic_launcher_${DEFAULT_ICON}"`,
  );
  updated = updated.replace(
    'android:roundIcon="@mipmap/ic_launcher_round"',
    `android:roundIcon="@mipmap/ic_launcher_${DEFAULT_ICON}"`,
  );
  if (!updated.includes('android:hardwareAccelerated=')) {
    updated = updated.replace('<application', '<application android:hardwareAccelerated="true"');
  }

  const activity = updated.match(ACTIVITY_PATTERN)?.[0];
  if (!activity) {
    fail('Could not find the .MainActivity entry in AndroidManifest.xml');
  }

  let removedLauncherFilter = false;
  const patchedActivity = activity.replace(/\n?[ \t]*<intent-filter>[\s\S]*?<\/intent-filter>/g, (filter) => {
    const isLauncherFilter = filter.includes('android.intent.action.MAIN')
      && (filter.includes('android.intent.category.LAUNCHER') || filter.includes('android.intent.category.LEANBACK_LAUNCHER'));
    if (!isLauncherFilter) {
      return filter;
    }
    removedLauncherFilter = true;
    return '';
  });
  if (!removedLauncherFilter && !hadAliases) {
    fail('Could not find the MAIN/LAUNCHER intent-filter on .MainActivity in AndroidManifest.xml');
  }

  const activityStart = updated.indexOf(activity);
  updated = `${updated.slice(0, activityStart)}${patchedActivity}${updated.slice(activityStart + activity.length)}`;

  const activityEnd = activityStart + patchedActivity.length;
  const aliases = ICONS.map((icon) => `\n\n${aliasBlock(icon)}`).join('');
  updated = `${updated.slice(0, activityEnd)}${aliases}${updated.slice(activityEnd)}`;

  for (const { id, alias } of ICONS) {
    const occurrences = updated.split(`android:name=".${alias}"`).length - 1;
    if (occurrences !== 1) {
      fail(`Expected exactly one .${alias} activity-alias, found ${occurrences}`);
    }
    if (!updated.includes(`android:icon="@mipmap/ic_launcher_${id}"`)) {
      fail(`Missing icon reference for .${alias}`);
    }
  }

  const finalActivity = updated.match(ACTIVITY_PATTERN)?.[0];
  if (!finalActivity) {
    fail('Could not find the .MainActivity entry after patching AndroidManifest.xml');
  }
  if (finalActivity.includes('android.intent.action.MAIN')) {
    fail('.MainActivity still declares a launcher intent-filter');
  }

  return updated;
}

function findMatchingBrace(source, openIndex) {
  let depth = 0;
  for (let index = openIndex; index < source.length; index += 1) {
    if (source[index] === '{') {
      depth += 1;
    } else if (source[index] === '}') {
      depth -= 1;
      if (depth === 0) {
        return index;
      }
    }
  }
  return -1;
}

function ensureKotlinImports(source) {
  let updated = source;
  for (const importPath of KOTLIN_IMPORTS) {
    const importPattern = new RegExp(`^import ${importPath.replaceAll('.', '\\.')}\\s*$`, 'm');
    if (importPattern.test(updated)) continue;

    const imports = [...updated.matchAll(/^import .*$/gm)];
    if (imports.length > 0) {
      const lastImport = imports[imports.length - 1];
      const insertAt = lastImport.index + lastImport[0].length;
      updated = `${updated.slice(0, insertAt)}\nimport ${importPath}${updated.slice(insertAt)}`;
    } else {
      const packageLine = /^package .*$/m.exec(updated);
      if (!packageLine) {
        fail('Could not find package declaration in MainActivity.kt');
      }
      const insertAt = packageLine.index + packageLine[0].length;
      updated = `${updated.slice(0, insertAt)}\n\nimport ${importPath}${updated.slice(insertAt)}`;
    }
  }
  return updated;
}

function buildWebViewMethod() {
  return `  @Suppress("DEPRECATION")
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    ${JS_INTERFACE_MARKER}
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      enableMorowEdgeToEdge()
      webView.setOnApplyWindowInsetsListener { _, insets ->
        val density = resources.displayMetrics.density
        val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
        val imeBottom = insets.getInsets(WindowInsets.Type.ime()).bottom
        val imeVisible = imeBottom > 0
        val topDp = bars.top / density
        val rightDp = bars.right / density
        val leftDp = bars.left / density
        val bottomDp = if (imeVisible) 0f else (bars.bottom / density).coerceAtLeast(8f)
        adjustWebViewForIme(webView, imeBottom)
        IconSwitcher.updateSafeArea(topDp, rightDp, bottomDp, leftDp)
        val imeVisibleFlag = if (imeVisible) "true" else "false"
        webView.post {
          webView.evaluateJavascript(
            "window.morowApplySafeAreaInsets&&window.morowApplySafeAreaInsets(" +
              topDp + "," + rightDp + "," + bottomDp + "," + leftDp + ")",
            null,
          )
          webView.evaluateJavascript(
            "document.body&&document.body.classList.toggle('keyboard-visible'," + imeVisibleFlag + ")",
            null,
          )
        }
        insets
      }
      webView.requestApplyInsets()
    } else {
      IconSwitcher.updateSafeArea(0f, 0f, 0f, 0f)
    }
  }

  private fun adjustWebViewForIme(webView: WebView, imeBottom: Int) {
    val params = webView.layoutParams ?: return
    val displayHeight = resources.displayMetrics.heightPixels
    val rootHeight = webView.rootView.height
    val alreadyResized = imeBottom > 0 && rootHeight > 0 && rootHeight <= displayHeight - imeBottom + 1
    val targetHeight = if (imeBottom > 0 && !alreadyResized && rootHeight > imeBottom) {
      rootHeight - imeBottom
    } else {
      ViewGroup.LayoutParams.MATCH_PARENT
    }
    if (params.height != targetHeight) {
      params.height = targetHeight
      webView.layoutParams = params
      webView.requestLayout()
    }
  }

  @Suppress("DEPRECATION")
  private fun enableMorowEdgeToEdge() {
    window.setDecorFitsSystemWindows(false)
    window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
    window.statusBarColor = Color.TRANSPARENT
    window.navigationBarColor = Color.TRANSPARENT
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      window.isStatusBarContrastEnforced = false
      window.isNavigationBarContrastEnforced = false
    }
  }
`;
}

function patchMainActivity(source) {
  if (source.includes(SAFE_AREA_MARKER) && source.includes(IME_MARKER) && source.includes('enableMorowEdgeToEdge')) {
    return source;
  }

  let updated = ensureKotlinImports(source);
  const classMatch = /class\s+MainActivity\s*:\s*TauriActivity\s*\(\s*\)\s*\{/.exec(updated);
  if (!classMatch) {
    fail('Could not find `class MainActivity : TauriActivity()` in MainActivity.kt');
  }
  const classOpenBrace = classMatch.index + classMatch[0].length - 1;
  const classCloseBrace = findMatchingBrace(updated, classOpenBrace);
  if (classCloseBrace === -1) {
    fail('Could not find the closing brace of the MainActivity class');
  }

  const existingOverridePattern = /override fun onWebViewCreate\(webView: WebView\)\s*\{/;
  const existingOverride = existingOverridePattern.exec(updated);
  const methodBlock = buildWebViewMethod();
  if (existingOverride) {
    const methodOpenBrace = existingOverride.index + existingOverride[0].length - 1;
    const methodCloseBrace = findMatchingBrace(updated, methodOpenBrace);
    if (methodCloseBrace === -1) {
      fail('Could not find the closing brace of onWebViewCreate in MainActivity.kt');
    }
    updated = `${updated.slice(0, existingOverride.index)}${methodBlock}${updated.slice(methodCloseBrace + 1)}`;
  } else {
    updated = `${updated.slice(0, classCloseBrace)}\n${methodBlock}${updated.slice(classCloseBrace)}`;
  }

  if (!updated.includes(JS_INTERFACE_MARKER) || !updated.includes(SAFE_AREA_MARKER) || !updated.includes(IME_MARKER)) {
    fail('Failed to patch MainActivity.kt for icons and Android safe areas');
  }
  return updated;
}

function iconSwitcherSource(packageName) {
  const iconMap = ICONS.map(({ id, alias }) => `      "${id}" to "${alias}",`).join('\n');

  return `package ${packageName}

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.util.Log
import android.view.View
import android.view.WindowInsetsController
import android.webkit.JavascriptInterface

class IconSwitcher(context: Context) {
  private val hostContext: Context = context
  private val appContext: Context = context.applicationContext ?: context
  private val packageManager = appContext.packageManager
  private val preferences = appContext.getSharedPreferences(PREFERENCES_NAME, Context.MODE_PRIVATE)

  init {
    enforceStoredIcon()
  }

  @JavascriptInterface
  fun getIcon(): String {
    val enabled = ICONS.filterValues { isEnabled(it) }.keys
    if (enabled.size == 1) {
      val id = enabled.first()
      preferences.edit().putString(KEY_ICON, id).apply()
      return id
    }
    return storedIcon()
  }

  @JavascriptInterface
  fun setIcon(id: String): String {
    if (!ICONS.containsKey(id)) {
      return "error: unknown icon: " + id
    }
    return try {
      applyIcon(id)
      "ok"
    } catch (error: Exception) {
      "error: " + (error.message ?: error.javaClass.simpleName)
    }
  }

  @JavascriptInterface
  fun getSafeAreaInsets(): String {
    return "$safeTop,$safeRight,$safeBottom,$safeLeft"
  }

  @JavascriptInterface
  fun setSystemBarAppearance(isDark: Boolean): String {
    val activity = hostContext as? Activity ?: return "error: no activity"
    activity.runOnUiThread {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        val controller = activity.window.insetsController
        if (controller != null) {
          val lightFlags = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
            WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
          controller.setSystemBarsAppearance(if (isDark) 0 else lightFlags, lightFlags)
        }
      } else {
        var flags = activity.window.decorView.systemUiVisibility
        if (isDark) {
          flags = flags and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv() and
            View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR.inv()
        } else {
          flags = flags or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or
            View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
        }
        activity.window.decorView.systemUiVisibility = flags
      }
    }
    return "ok"
  }

  private fun enforceStoredIcon() {
    val stored = storedIcon()
    val enabled = ICONS.filterValues { isEnabled(it) }.keys
    if (enabled.size == 1 && enabled.first() == stored) {
      preferences.edit().putString(KEY_ICON, stored).apply()
      return
    }
    try {
      applyIcon(stored)
    } catch (error: Exception) {
      Log.w("IconSwitcher", "Keep the manifest default when the component update fails", error)
    }
  }

  private fun storedIcon(): String {
    val stored = preferences.getString(KEY_ICON, null)
    return if (stored != null && ICONS.containsKey(stored)) stored else DEFAULT_ICON
  }

  private fun applyIcon(id: String) {
    for ((variant, alias) in ICONS) {
      val component = ComponentName(appContext.packageName, appContext.packageName + "." + alias)
      val state = if (variant == id) {
        PackageManager.COMPONENT_ENABLED_STATE_ENABLED
      } else {
        PackageManager.COMPONENT_ENABLED_STATE_DISABLED
      }
      if (packageManager.getComponentEnabledSetting(component) != state) {
        packageManager.setComponentEnabledSetting(component, state, PackageManager.DONT_KILL_APP)
      }
    }
    preferences.edit().putString(KEY_ICON, id).apply()
  }

  private fun isEnabled(alias: String): Boolean {
    val component = ComponentName(appContext.packageName, appContext.packageName + "." + alias)
    val state = packageManager.getComponentEnabledSetting(component)
    return state == PackageManager.COMPONENT_ENABLED_STATE_ENABLED ||
      (state == PackageManager.COMPONENT_ENABLED_STATE_DEFAULT && alias == ICONS.getValue(DEFAULT_ICON))
  }

  companion object {
    private const val PREFERENCES_NAME = "morow_android_icons"
    private const val KEY_ICON = "icon"
    private const val DEFAULT_ICON = "morow"
    private val ICONS = linkedMapOf(
${iconMap}
    )

    @Volatile
    private var safeTop = 0f

    @Volatile
    private var safeRight = 0f

    @Volatile
    private var safeBottom = 0f

    @Volatile
    private var safeLeft = 0f

    fun updateSafeArea(top: Float, right: Float, bottom: Float, left: Float) {
      safeTop = top
      safeRight = right
      safeBottom = bottom
      safeLeft = left
    }
  }
}
`;
}

function patchProguard(source, packageName) {
  const block = [
    '# morowGram icon switcher start',
    `-keep class ${packageName}.IconSwitcher { *; }`,
    `-keepclassmembers class ${packageName}.IconSwitcher {`,
    '    @android.webkit.JavascriptInterface <methods>;',
    '}',
    '# morowGram icon switcher end',
  ].join('\n');
  const pattern = /# morowGram icon switcher start[\s\S]*?# morowGram icon switcher end/;
  if (pattern.test(source)) {
    return source.replace(pattern, () => block);
  }
  return `${source.trimEnd()}\n\n${block}\n`;
}

function foregroundXml({ foreground }) {
  const paths = TELEGRAM_LOGO_PATHS.map(({ data, opacity }) => `        <path
            android:fillColor="${foreground}"
            android:fillAlpha="${opacity}"
            android:pathData="${data}" />`).join('\n');

  return `<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="240"
    android:viewportHeight="240">
    <group
        android:scaleX="0.76"
        android:scaleY="0.76"
        android:translateX="23.2"
        android:translateY="27.6">
${paths}
    </group>
</vector>
`;
}

function backgroundXml([startColor, endColor]) {
  return `<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android"
    android:shape="rectangle">
    <gradient
        android:angle="315"
        android:endColor="${endColor}"
        android:startColor="${startColor}" />
</shape>
`;
}

function adaptiveIconXml(iconId) {
  return `<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/ic_launcher_bg_${iconId}" />
    <foreground android:drawable="@drawable/ic_launcher_fg_${iconId}" />
</adaptive-icon>
`;
}

function writeIconResources() {
  for (const { id, colors, foreground } of ICONS) {
    writeFile(join(RES_DIR, 'drawable', `ic_launcher_bg_${id}.xml`), backgroundXml(colors));
    writeFile(join(RES_DIR, 'drawable', `ic_launcher_fg_${id}.xml`), foregroundXml({ foreground }));
    writeFile(join(RES_DIR, 'mipmap-anydpi-v26', `ic_launcher_${id}.xml`), adaptiveIconXml(id));
  }

  writeFile(join(RES_DIR, 'mipmap-anydpi-v26', 'ic_launcher.xml'), adaptiveIconXml(DEFAULT_ICON));
  writeFile(join(RES_DIR, 'mipmap-anydpi-v26', 'ic_launcher_round.xml'), adaptiveIconXml(DEFAULT_ICON));
}

function patchBuildGradle(source) {
  const displayVersion = formatDisplayVersion(PACKAGE_VERSION);
  const buildNumber = formatBuildNumber(PACKAGE_VERSION);
  let updated = source;

  if (!/^([ \t]*)versionCode\s*=.*$/m.test(updated)) {
    fail('Could not find versionCode in Android app/build.gradle.kts');
  }
  if (!/^([ \t]*)versionName\s*=.*$/m.test(updated)) {
    fail('Could not find versionName in Android app/build.gradle.kts');
  }

  updated = updated.replace(
    /^([ \t]*)versionCode\s*=.*$/m,
    `$1versionCode = ${buildNumber}`,
  );
  updated = updated.replace(
    /^([ \t]*)versionName\s*=.*$/m,
    `$1versionName = "${displayVersion}"`,
  );

  return updated;
}

function main() {
  if (!existsSync(ANDROID_DIR)) {
    fail(`Android project not found at ${ANDROID_DIR}; run \`npx tauri android init --ci --skip-targets-install\` first`);
  }
  if (!existsSync(RES_DIR)) {
    fail(`Android resources directory not found at ${RES_DIR}; run \`npx tauri android init --ci --skip-targets-install\` first`);
  }

  const manifest = readRequired(MANIFEST_PATH, 'run `npx tauri android init` first');
  const mainActivityPath = findMainActivityFile();
  const mainActivitySource = readRequired(mainActivityPath);
  const packageMatch = /^package\s+([\w.]+)\s*$/m.exec(mainActivitySource);
  if (!packageMatch) {
    fail(`Could not find the package declaration in ${mainActivityPath}`);
  }
  const packageName = packageMatch[1];

  writeFile(MANIFEST_PATH, patchManifest(manifest));
  writeFile(mainActivityPath, patchMainActivity(mainActivitySource));
  writeFile(join(dirname(mainActivityPath), 'IconSwitcher.kt'), iconSwitcherSource(packageName));
  writeFile(
    PROGUARD_PATH,
    patchProguard(readRequired(PROGUARD_PATH, 'run `npx tauri android init` first'), packageName),
  );
  writeFile(BUILD_GRADLE_PATH, patchBuildGradle(readRequired(BUILD_GRADLE_PATH, 'run `npx tauri android init` first')));
  writeIconResources();

  console.log(
    `Patched Android launcher icons (${ICONS.length}), manifest, MainActivity, safe areas, IME handling and build properties`
      + ` (${formatDisplayVersion(PACKAGE_VERSION)} / ${formatBuildNumber(PACKAGE_VERSION)})`,
  );
}

try {
  main();
} catch (error) {
  console.error(`patch-android-icons: ${error instanceof Error ? error.message : String(error)}`);
  process.exit(1);
}
