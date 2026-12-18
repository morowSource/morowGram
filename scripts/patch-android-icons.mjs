import {
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ANDROID_DIR = join(REPO_ROOT, 'tauri', 'gen', 'android');
const MAIN_DIR = join(ANDROID_DIR, 'app', 'src', 'main');
const MANIFEST_PATH = join(MAIN_DIR, 'AndroidManifest.xml');
const RES_DIR = join(MAIN_DIR, 'res');
const PROGUARD_PATH = join(ANDROID_DIR, 'app', 'proguard-rules.pro');

const ICONS = [
  { id: 'morow', alias: 'IconMorow', colors: ['#4C86FF', '#1B2F87'], enabled: true },
  { id: 'night', alias: 'IconNight', colors: ['#2C3650', '#0A0E16'] },
  { id: 'gold', alias: 'IconGold', colors: ['#C9992A', '#8E6412'] },
  { id: 'coral', alias: 'IconCoral', colors: ['#FF9A8C', '#D64F5A'] },
];
const DEFAULT_ICON = 'morow';
const BRAND_FOREGROUND = 'ic_launcher_brand_foreground';
const JS_INTERFACE_MARKER = 'webView.addJavascriptInterface(IconSwitcher(applicationContext), "MorowAndroid")';
const ACTIVITY_PATTERN = /<activity(?=\s)(?=[^>]*android:name="(?:[^"]*\.)?MainActivity")[^>]*>[\s\S]*?<\/activity>/;
const ALIAS_PATTERN = /\n\n[ \t]*<activity-alias(?=[^>]*android:name="\.Icon(?:Morow|Night|Gold|Coral)")[^>]*>[\s\S]*?<\/activity-alias>/g;
const PAPER_PLANE_PATH = 'M2.01,21 L23,12 L2.01,3 L2,10 L17,12 L2,14 Z';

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

function patchMainActivity(source) {
  const hasOverride = source.includes('override fun onWebViewCreate(webView: WebView)');
  const hasInterface = source.includes(JS_INTERFACE_MARKER);
  if (hasOverride && hasInterface) {
    return source;
  }
  if (hasOverride !== hasInterface) {
    fail('MainActivity.kt has an incomplete icon-switcher patch; delete tauri/gen/android and run `npx tauri android init` again');
  }

  let updated = source;
  if (!/^import android\.webkit\.WebView\s*$/m.test(updated)) {
    const imports = [...updated.matchAll(/^import .*$/gm)];
    if (imports.length > 0) {
      const lastImport = imports[imports.length - 1];
      const insertAt = lastImport.index + lastImport[0].length;
      updated = `${updated.slice(0, insertAt)}\nimport android.webkit.WebView${updated.slice(insertAt)}`;
    } else {
      const packageLine = /^package .*$/m.exec(updated);
      if (!packageLine) {
        fail('Could not find package declaration in MainActivity.kt');
      }
      const insertAt = packageLine.index + packageLine[0].length;
      updated = `${updated.slice(0, insertAt)}\n\nimport android.webkit.WebView${updated.slice(insertAt)}`;
    }
  }

  const classMatch = /class\s+MainActivity\s*:\s*TauriActivity\s*\(\s*\)\s*\{/.exec(updated);
  if (!classMatch) {
    fail('Could not find `class MainActivity : TauriActivity()` in MainActivity.kt');
  }
  const openBrace = classMatch.index + classMatch[0].length - 1;
  const closeBrace = findMatchingBrace(updated, openBrace);
  if (closeBrace === -1) {
    fail('Could not find the closing brace of the MainActivity class');
  }

  const override = `\n  override fun onWebViewCreate(webView: WebView) {\n    super.onWebViewCreate(webView)\n    ${JS_INTERFACE_MARKER}\n  }\n`;
  updated = `${updated.slice(0, closeBrace)}${override}${updated.slice(closeBrace)}`;

  if (!updated.includes(JS_INTERFACE_MARKER)) {
    fail('Failed to add onWebViewCreate to MainActivity.kt');
  }
  return updated;
}

function iconSwitcherSource(packageName) {
  return `package ${packageName}

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.util.Log
import android.webkit.JavascriptInterface

class IconSwitcher(context: Context) {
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
      "morow" to "IconMorow",
      "night" to "IconNight",
      "gold" to "IconGold",
      "coral" to "IconCoral",
    )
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

function foregroundXml() {
  return `<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <group
        android:scaleX="2.25"
        android:scaleY="2.25"
        android:translateX="27"
        android:translateY="27">
        <path
            android:fillColor="#FFFFFF"
            android:pathData="${PAPER_PLANE_PATH}" />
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
    <foreground android:drawable="@drawable/${BRAND_FOREGROUND}" />
</adaptive-icon>
`;
}

function writeIconResources() {
  writeFile(join(RES_DIR, 'drawable', `${BRAND_FOREGROUND}.xml`), foregroundXml());

  for (const { id, colors } of ICONS) {
    writeFile(join(RES_DIR, 'drawable', `ic_launcher_bg_${id}.xml`), backgroundXml(colors));
    writeFile(join(RES_DIR, 'mipmap-anydpi-v26', `ic_launcher_${id}.xml`), adaptiveIconXml(id));
  }

  // Create the default adaptive icon only when `tauri icon` did not generate it from the brand icon
  writeFile(join(RES_DIR, 'mipmap-anydpi-v26', 'ic_launcher.xml'), adaptiveIconXml(DEFAULT_ICON));
  writeFile(join(RES_DIR, 'mipmap-anydpi-v26', 'ic_launcher_round.xml'), adaptiveIconXml(DEFAULT_ICON));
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
  writeIconResources();

  console.log('Patched Android launcher icons, manifest, MainActivity and ProGuard rules');
}

try {
  main();
} catch (error) {
  console.error(`patch-android-icons: ${error instanceof Error ? error.message : String(error)}`);
  process.exit(1);
}
