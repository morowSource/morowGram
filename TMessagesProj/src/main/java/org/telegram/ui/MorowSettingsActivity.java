package org.telegram.ui;

import static org.telegram.messenger.LocaleController.getString;

import android.content.Context;
import android.content.pm.PackageInfo;
import android.graphics.Typeface;
import android.view.Gravity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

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

import java.util.ArrayList;

/**
 * morowGram's own settings screen: brand header, about, launcher icon picker and interface toggles.
 * It is a clean, self-contained screen entered from the main settings list.
 */
public class MorowSettingsActivity extends UniversalFragment {

    private static final int ID_ABOUT = 1;
    private static final int ID_ICON = 2;
    private static final int ID_NEWS = 3;
    private static final int ID_HIDE_PHONE = 4;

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
        }
    }

    @Override
    protected boolean onLongClick(UItem item, View view, int position, float x, float y) {
        return false;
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
