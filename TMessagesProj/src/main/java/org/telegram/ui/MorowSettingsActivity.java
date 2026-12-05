package org.telegram.ui;

import static org.telegram.messenger.LocaleController.getString;

import android.content.Context;
import android.content.pm.PackageInfo;
import android.graphics.Typeface;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import org.telegram.messenger.AndroidUtilities;
import org.telegram.messenger.ApplicationLoader;
import org.telegram.messenger.FileLog;
import org.telegram.messenger.R;
import org.telegram.ui.ActionBar.AlertDialog;
import org.telegram.ui.ActionBar.Theme;
import org.telegram.ui.Components.LayoutHelper;
import org.telegram.ui.Components.RecyclerListView;
import org.telegram.ui.Components.UItem;
import org.telegram.ui.Components.UniversalAdapter;
import org.telegram.ui.Components.UniversalFragment;
import org.telegram.utils.settings.SharedSettings;

import lol.morow.gram.rust.MorowRustBridge;

import org.json.JSONArray;
import org.json.JSONObject;

import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.Locale;

/**
 * morowGram's own settings screen: brand header, about, launcher icon picker and interface toggles.
 * It is a clean, self-contained screen entered from the main settings list.
 */
public class MorowSettingsActivity extends UniversalFragment {

    private static final int ID_ABOUT = 1;
    private static final int ID_ICON = 2;
    private static final int ID_NEWS = 3;
    private static final int ID_HIDE_PHONE = 4;
    private static final int ID_RUST = 5;
    private static final int ID_CLEAN_LINKS = 6;
    private static final int ID_REGDATE = 7;
    private static final int ID_PROXY = 8;
    private static final int ID_CLEAN_TEXT = 9;
    private static final int ID_CHECK_LINK = 10;
    private static final int ID_ADBLOCK = 11;

    private FrameLayout logoBanner;

    @Override
    protected boolean useSimpleActionBar() {
        return true;
    }

    @Override
    public boolean isSupportEdgeToEdge() {
        return true;
    }

    @Override
    protected CharSequence getTitle() {
        return getString(R.string.MorowSettingsTitle);
    }

    @Override
    public View createView(Context context) {
        setHasOwnBackground(true);
        fragmentView = super.createView(context);
        listView.setSections();
        listView.setSectionsDrawBackground(true);
        return fragmentView;
    }

    @Override
    protected RecyclerListView getListViewForSimpleGlass() {
        return listView;
    }

    private FrameLayout buildLogoBanner(Context context) {
        final FrameLayout box = new FrameLayout(context);
        box.setPadding(0, AndroidUtilities.dp(28), 0, AndroidUtilities.dp(12));

        final LinearLayout column = new LinearLayout(context);
        column.setOrientation(LinearLayout.VERTICAL);
        column.setGravity(Gravity.CENTER_HORIZONTAL);

        final ImageView logo = new ImageView(context);
        logo.setImageResource(R.drawable.morow_logo);
        column.addView(logo, LayoutHelper.createLinear(76, 76, Gravity.CENTER_HORIZONTAL));

        final TextView title = new TextView(context);
        title.setText(getString(R.string.AppName));
        title.setTextSize(android.util.TypedValue.COMPLEX_UNIT_DIP, 24);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        title.setTextColor(getThemedColor(Theme.key_windowBackgroundWhiteBlackText));
        column.addView(title, LayoutHelper.createLinear(LayoutHelper.WRAP_CONTENT, LayoutHelper.WRAP_CONTENT, Gravity.CENTER_HORIZONTAL, 0, 10, 0, 0));

        final TextView subtitle = new TextView(context);
        subtitle.setText(getString(R.string.MorowSettingsSubtitle));
        subtitle.setTextSize(android.util.TypedValue.COMPLEX_UNIT_DIP, 13);
        subtitle.setTextColor(getThemedColor(Theme.key_windowBackgroundWhiteGrayText));
        column.addView(subtitle, LayoutHelper.createLinear(LayoutHelper.WRAP_CONTENT, LayoutHelper.WRAP_CONTENT, Gravity.CENTER_HORIZONTAL, 0, 4, 0, 0));

        box.addView(column, LayoutHelper.createFrame(LayoutHelper.WRAP_CONTENT, LayoutHelper.WRAP_CONTENT, Gravity.CENTER_HORIZONTAL));
        return box;
    }

    @Override
    protected void fillItems(ArrayList<UItem> items, UniversalAdapter adapter) {
        if (logoBanner == null && listView != null) {
            logoBanner = buildLogoBanner(listView.getContext());
        }
        if (logoBanner != null) {
            items.add(UItem.asCustomShadow(logoBanner));
        }

        items.add(UItem.asHeader(getString(R.string.MorowAboutSection)));
        items.add(UItem.asButton(ID_ABOUT, getString(R.string.MorowAboutRow), appVersion()));
        items.add(UItem.asShadow(getString(R.string.MorowAboutInfo)));

        items.add(UItem.asHeader(getString(R.string.MorowAppearanceSection)));
        items.add(UItem.asButton(ID_ICON, getString(R.string.MorowIconTitle), currentIconTitle()));
        items.add(UItem.asShadow(getString(R.string.MorowIconInfo)));

        items.add(UItem.asHeader(getString(R.string.MorowInterfaceSection)));
        items.add(UItem.asCheck(ID_NEWS, getString(R.string.MorowShowNewsTab)).setChecked(SharedSettings.morowShowNewsTab.get()));
        items.add(UItem.asShadow(getString(R.string.MorowShowNewsTabInfo)));
        items.add(UItem.asCheck(ID_HIDE_PHONE, getString(R.string.MorowHidePhone)).setChecked(SharedSettings.morowHidePhone.get()));
        items.add(UItem.asShadow(getString(R.string.MorowHidePhoneInfo)));
        items.add(UItem.asCheck(ID_CLEAN_LINKS, getString(R.string.MorowCleanLinks)).setChecked(SharedSettings.morowCleanLinks.get()));
        items.add(UItem.asShadow(getString(R.string.MorowCleanLinksInfo)));
        items.add(UItem.asCheck(ID_ADBLOCK, getString(R.string.MorowAdBlock)).setChecked(SharedSettings.morowAdBlock.get()));
        items.add(UItem.asShadow(getString(R.string.MorowAdBlockInfo)));

        items.add(UItem.asHeader(getString(R.string.MorowToolsSection)));
        items.add(UItem.asButton(ID_REGDATE, getString(R.string.MorowToolRegdate), ""));
        items.add(UItem.asShadow(getString(R.string.MorowToolRegdateInfo)));
        items.add(UItem.asButton(ID_PROXY, getString(R.string.MorowToolProxy), ""));
        items.add(UItem.asShadow(getString(R.string.MorowToolProxyInfo)));
        items.add(UItem.asButton(ID_CLEAN_TEXT, getString(R.string.MorowToolCleanText), ""));
        items.add(UItem.asShadow(getString(R.string.MorowToolCleanTextInfo)));
        items.add(UItem.asButton(ID_CHECK_LINK, getString(R.string.MorowToolCheckLink), ""));
        items.add(UItem.asShadow(getString(R.string.MorowToolCheckLinkInfo)));

        items.add(UItem.asHeader(getString(R.string.MorowNativeSection)));
        items.add(UItem.asButton(ID_RUST, getString(R.string.MorowRustDiagRow), rustStatus()));
        items.add(UItem.asShadow(getString(R.string.MorowRustDiagInfo)));
    }

    @Override
    protected void onClick(UItem item, View view, int position, float x, float y) {
        if (item.id == ID_ABOUT) {
            showAbout();
        } else if (item.id == ID_ICON) {
            showIconPicker();
        } else if (item.id == ID_NEWS) {
            SharedSettings.morowShowNewsTab.set(!SharedSettings.morowShowNewsTab.get());
            listView.adapter.update(true);
        } else if (item.id == ID_HIDE_PHONE) {
            SharedSettings.morowHidePhone.set(!SharedSettings.morowHidePhone.get());
            listView.adapter.update(true);
        } else if (item.id == ID_RUST) {
            showRustDiagnostics();
        } else if (item.id == ID_CLEAN_LINKS) {
            SharedSettings.morowCleanLinks.set(!SharedSettings.morowCleanLinks.get());
            listView.adapter.update(true);
        } else if (item.id == ID_REGDATE) {
            showRegDateDialog();
        } else if (item.id == ID_PROXY) {
            showProxyDialog();
        } else if (item.id == ID_CLEAN_TEXT) {
            showCleanTextDialog();
        } else if (item.id == ID_CHECK_LINK) {
            showCheckLinkDialog();
        } else if (item.id == ID_ADBLOCK) {
            SharedSettings.morowAdBlock.set(!SharedSettings.morowAdBlock.get());
            listView.adapter.update(true);
        }
    }

    @Override
    protected boolean onLongClick(UItem item, View view, int position, float x, float y) {
        return false;
    }

    private String rustStatus() {
        if (!MorowRustBridge.isLoaded()) {
            return getString(R.string.MorowRustUnavailable);
        }
        try {
            return "v" + MorowRustBridge.version();
        } catch (Throwable t) {
            return getString(R.string.MorowRustUnavailable);
        }
    }

    private void showRustDiagnostics() {
        final StringBuilder sb = new StringBuilder();
        if (!MorowRustBridge.isLoaded()) {
            sb.append(getString(R.string.MorowRustUnavailable));
            final Throwable err = MorowRustBridge.getLoadError();
            if (err != null) {
                sb.append("\n\n").append(err);
            }
        } else {
            try {
                sb.append(MorowRustBridge.infoJson()).append("\n\n");
                // Live self-test: proves the JNI path works, not just that the .so loaded.
                final String digest = MorowRustBridge.sha256Hex("abc".getBytes(StandardCharsets.UTF_8));
                sb.append("sha256(\"abc\") = ").append(digest);
                sb.append("\n").append(digest.equals("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad") ? "OK" : "MISMATCH");
            } catch (Throwable t) {
                sb.append(t);
            }
        }
        final AlertDialog.Builder builder = new AlertDialog.Builder(getParentActivity());
        builder.setTitle(getString(R.string.MorowRustDiagTitle));
        builder.setMessage(sb.toString());
        builder.setPositiveButton(getString(R.string.OK), null);
        showDialog(builder.create());
    }

    private EditText buildToolInput(Context ctx, int inputType, int hintRes) {
        final EditText edit = new EditText(ctx);
        edit.setInputType(inputType);
        edit.setHint(hintRes);
        edit.setSingleLine(true);
        edit.setTextSize(android.util.TypedValue.COMPLEX_UNIT_DIP, 16);
        return edit;
    }

    private View wrapInput(Context ctx, EditText edit) {
        final FrameLayout box = new FrameLayout(ctx);
        box.setPadding(AndroidUtilities.dp(24), AndroidUtilities.dp(8), AndroidUtilities.dp(24), 0);
        box.addView(edit, LayoutHelper.createFrame(LayoutHelper.MATCH_PARENT, LayoutHelper.WRAP_CONTENT));
        return box;
    }

    private void showRegDateDialog() {
        final Context ctx = getParentActivity();
        final EditText edit = buildToolInput(ctx, InputType.TYPE_CLASS_NUMBER, R.string.MorowUserIdHint);
        final AlertDialog.Builder builder = new AlertDialog.Builder(ctx);
        builder.setTitle(getString(R.string.MorowToolRegdateTitle));
        builder.setView(wrapInput(ctx, edit));
        builder.setNegativeButton(getString(R.string.Cancel), null);
        builder.setPositiveButton(getString(R.string.OK), (dialog, which) -> {
            long id;
            try {
                id = Long.parseLong(edit.getText().toString().trim());
            } catch (NumberFormatException e) {
                id = 0;
            }
            if (id <= 0) {
                Toast.makeText(ctx, getString(R.string.MorowInvalidId), Toast.LENGTH_SHORT).show();
                return;
            }
            showRegDateResult(id);
        });
        showDialog(builder.create());
    }

    private void showRegDateResult(long id) {
        String message;
        try {
            final String json = MorowRustBridge.estimateRegDate(id);
            if (json == null) {
                message = getString(R.string.MorowInvalidId);
            } else {
                final JSONObject o = new JSONObject(json);
                final long unix = o.getLong("unix");
                final String confidence = confidenceLabel(o.optString("confidence", "Low"));
                final String date = new SimpleDateFormat("d MMMM yyyy", Locale.getDefault())
                        .format(new Date(unix * 1000L));
                message = ApplicationLoader.applicationContext.getResources().getString(R.string.MorowRegdateApprox, date)
                        + "\n" + ApplicationLoader.applicationContext.getResources().getString(R.string.MorowConfidence, confidence);
            }
        } catch (Throwable t) {
            message = t.toString();
        }
        final AlertDialog.Builder builder = new AlertDialog.Builder(getParentActivity());
        builder.setTitle(getString(R.string.MorowToolRegdateTitle));
        builder.setMessage(message);
        builder.setPositiveButton(getString(R.string.OK), null);
        showDialog(builder.create());
    }

    private void showProxyDialog() {
        final Context ctx = getParentActivity();
        final EditText edit = buildToolInput(ctx, InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI, R.string.MorowProxyHint);
        final AlertDialog.Builder builder = new AlertDialog.Builder(ctx);
        builder.setTitle(getString(R.string.MorowProxyTitle));
        builder.setView(wrapInput(ctx, edit));
        builder.setNegativeButton(getString(R.string.Cancel), null);
        builder.setPositiveButton(getString(R.string.OK), (dialog, which) -> showProxyResult(edit.getText().toString().trim()));
        showDialog(builder.create());
    }

    private void showProxyResult(String uri) {
        String message;
        try {
            final String json = MorowRustBridge.parseProxy(uri);
            if (json == null) {
                message = getString(R.string.MorowProxyInvalid);
            } else {
                final JSONObject o = new JSONObject(json);
                final StringBuilder sb = new StringBuilder();
                sb.append(ApplicationLoader.applicationContext.getResources().getString(R.string.MorowProxyKind, o.optString("kind", "?")));
                sb.append("\n").append(ApplicationLoader.applicationContext.getResources().getString(R.string.MorowProxyHost, o.optString("host", "?")));
                sb.append("\n").append(ApplicationLoader.applicationContext.getResources().getString(R.string.MorowProxyPort, o.optInt("port", 0)));
                final String name = o.optString("name", "");
                if (!name.isEmpty()) {
                    sb.append("\n").append(ApplicationLoader.applicationContext.getResources().getString(R.string.MorowProxyName, name));
                }
                message = sb.toString();
            }
        } catch (Throwable t) {
            message = getString(R.string.MorowProxyInvalid);
        }
        final AlertDialog.Builder builder = new AlertDialog.Builder(getParentActivity());
        builder.setTitle(getString(R.string.MorowProxyTitle));
        builder.setMessage(message);
        builder.setPositiveButton(getString(R.string.OK), null);
        showDialog(builder.create());
    }

    private String confidenceLabel(String raw) {
        if ("High".equals(raw)) {
            return getString(R.string.MorowConfHigh);
        } else if ("Medium".equals(raw)) {
            return getString(R.string.MorowConfMedium);
        }
        return getString(R.string.MorowConfLow);
    }

    private void showCleanTextDialog() {
        final Context ctx = getParentActivity();
        final EditText edit = new EditText(ctx);
        edit.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        edit.setHint(getString(R.string.MorowCleanTextHint));
        edit.setMinLines(3);
        edit.setGravity(Gravity.TOP | Gravity.START);
        final AlertDialog.Builder builder = new AlertDialog.Builder(ctx);
        builder.setTitle(getString(R.string.MorowToolCleanTextTitle));
        builder.setView(wrapInput(ctx, edit));
        builder.setNegativeButton(getString(R.string.Cancel), null);
        builder.setPositiveButton(getString(R.string.OK), (dialog, which) -> {
            String result;
            try {
                result = MorowRustBridge.sanitizeText(edit.getText().toString());
            } catch (Throwable t) {
                result = t.toString();
            }
            if (result == null || result.isEmpty()) {
                result = getString(R.string.MorowCleanTextEmpty);
            }
            final AlertDialog.Builder out = new AlertDialog.Builder(ctx);
            out.setTitle(getString(R.string.MorowToolCleanTextTitle));
            out.setMessage(result);
            out.setPositiveButton(getString(R.string.OK), null);
            showDialog(out.create());
        });
        showDialog(builder.create());
    }

    private void showCheckLinkDialog() {
        final Context ctx = getParentActivity();
        final EditText edit = buildToolInput(ctx, InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI, R.string.MorowCheckLinkHint);
        final AlertDialog.Builder builder = new AlertDialog.Builder(ctx);
        builder.setTitle(getString(R.string.MorowCheckLinkTitle));
        builder.setView(wrapInput(ctx, edit));
        builder.setNegativeButton(getString(R.string.Cancel), null);
        builder.setPositiveButton(getString(R.string.OK), (dialog, which) -> showCheckLinkResult(edit.getText().toString().trim()));
        showDialog(builder.create());
    }

    private void showCheckLinkResult(String url) {
        String message;
        try {
            final String json = MorowRustBridge.analyzeUrl(url);
            final JSONObject o = new JSONObject(json);
            final JSONArray reasons = o.optJSONArray("reasons");
            if (reasons == null || reasons.length() == 0) {
                message = getString(R.string.MorowCheckLinkSafe);
            } else {
                final StringBuilder sb = new StringBuilder();
                sb.append(ApplicationLoader.applicationContext.getResources().getString(R.string.MorowCheckLinkScore, o.optInt("score", 0))).append("\n\n");
                for (int i = 0; i < reasons.length(); i++) {
                    sb.append("\u2022 ").append(reasons.optString(i)).append('\n');
                }
                message = sb.toString().trim();
            }
        } catch (Throwable t) {
            message = getString(R.string.MorowCheckLinkSafe);
        }
        final AlertDialog.Builder builder = new AlertDialog.Builder(getParentActivity());
        builder.setTitle(getString(R.string.MorowCheckLinkTitle));
        builder.setMessage(message);
        builder.setPositiveButton(getString(R.string.OK), null);
        showDialog(builder.create());
    }

    private void showAbout() {
        final AlertDialog.Builder builder = new AlertDialog.Builder(getParentActivity());
        builder.setTitle(getString(R.string.AppName));
        builder.setMessage(getString(R.string.MorowAboutText) + "\n\n" + appVersion());
        builder.setPositiveButton(getString(R.string.OK), null);
        showDialog(builder.create());
    }

    private void showIconPicker() {
        final LauncherIconController.LauncherIcon[] icons = LauncherIconController.LauncherIcon.values();
        final CharSequence[] titles = new CharSequence[icons.length];
        for (int i = 0; i < icons.length; i++) {
            titles[i] = getString(icons[i].title);
        }
        final AlertDialog.Builder builder = new AlertDialog.Builder(getParentActivity());
        builder.setTitle(getString(R.string.MorowIconTitle));
        builder.setItems(titles, (dialog, which) -> {
            LauncherIconController.setIcon(icons[which]);
            if (listView != null && listView.adapter != null) {
                listView.adapter.update(true);
            }
        });
        showDialog(builder.create());
    }

    private String currentIconTitle() {
        for (LauncherIconController.LauncherIcon icon : LauncherIconController.LauncherIcon.values()) {
            if (LauncherIconController.isEnabled(icon)) {
                return getString(icon.title);
            }
        }
        return getString(R.string.AppIconDefault);
    }

    private String appVersion() {
        try {
            final PackageInfo info = ApplicationLoader.applicationContext.getPackageManager()
                    .getPackageInfo(ApplicationLoader.applicationContext.getPackageName(), 0);
            return "v" + info.versionName;
        } catch (Exception e) {
            FileLog.e(e);
            return "";
        }
    }
}
