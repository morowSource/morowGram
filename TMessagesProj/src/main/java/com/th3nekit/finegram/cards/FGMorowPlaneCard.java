package com.th3nekit.finegram.cards;

import android.content.Context;
import android.view.View;
import org.telegram.messenger.R;
import org.telegram.ui.ActionBar.BaseFragment;
import org.telegram.ui.ActionBar.Theme;
import org.telegram.ui.Components.BulletinFactory;

/**
 * Single sleek morowGram paper plane replacing multi-card strips under chat list tabs.
 */
public class FGMorowPlaneCard extends FGCard {

    public FGMorowPlaneCard(Context context, Theme.ResourcesProvider resourcesProvider) {
        super(context, resourcesProvider);
        setIcon(R.drawable.msg_morow_plane);
        textView.setVisibility(View.GONE);
        setText("", false);
    }

    @Override
    public int getCardId() {
        return FGCardType.MOROW_PLANE.id;
    }

    @Override
    public long getRefreshInterval() {
        return 0;
    }

    @Override
    public void onUpdateData(boolean force) {
        setIcon(R.drawable.msg_morow_plane);
        textView.setVisibility(View.GONE);
        setText("", false);
    }

    @Override
    protected boolean isBranded() {
        return true;
    }

    @Override
    public void updateColors() {
        applyColorMode();
    }

    @Override
    public void onCardClicked() {
        BaseFragment fragment = getHostFragment();
        if (fragment != null) {
            BulletinFactory.of(fragment)
                    .createSimpleBulletin(R.drawable.msg_morow_plane, "morowGram n4.0.0 - nightly\nОфициальный канал: @morowgram")
                    .show();
        }
    }

    @Override
    public boolean onCardLongClicked() {
        onCardClicked();
        return true;
    }
}
