package org.telegram.ui;

import android.animation.Animator;
import android.animation.AnimatorListenerAdapter;
import android.animation.ObjectAnimator;
import android.animation.ValueAnimator;
import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RadialGradient;
import android.graphics.Shader;
import android.os.Build;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.animation.DecelerateInterpolator;
import android.view.animation.OvershootInterpolator;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.telegram.messenger.AndroidUtilities;
import org.telegram.messenger.ApplicationLoader;
import org.telegram.messenger.FileLog;
import org.telegram.messenger.R;
import org.telegram.ui.ActionBar.Theme;

/**
 * First-launch (and after-update) branded intro: the morowGram logo scales up
 * with a soft radial glow behind it, then the wordmark fades in.
 */
public class MorowSplash {

    private static final String PREF_NAME = "morow_splash";
    private static final String PREF_VERSION = "shown_version";

    private static final long INTRO_DURATION = 1800L;
    private static final long FADE_OUT_DURATION = 400L;

    private static boolean shownThisProcess;

    public static void showIfNeeded(Activity activity) {
        if (activity == null || shownThisProcess) {
            return;
        }
        int versionCode = currentVersionCode(activity);
        SharedPreferences prefs = ApplicationLoader.applicationContext
                .getSharedPreferences(PREF_NAME, Activity.MODE_PRIVATE);
        boolean firstRun = prefs.getInt(PREF_VERSION, -1) != versionCode;
        if (!firstRun) {
            return;
        }
        prefs.edit().putInt(PREF_VERSION, versionCode).apply();
        shownThisProcess = true;
        ViewGroup parent = activity.findViewById(android.R.id.content);
        if (parent == null) {
            parent = (ViewGroup) activity.getWindow().getDecorView();
        }
        show(activity, parent);
    }

    private static int currentVersionCode(Context context) {
        try {
            PackageInfo info = context.getPackageManager()
                    .getPackageInfo(context.getPackageName(), 0);
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                return (int) info.getLongVersionCode();
            }
            return info.versionCode;
        } catch (Exception e) {
            FileLog.e(e);
            return 0;
        }
    }

    @SuppressLint("ViewConstructor")
    private static class GlowView extends View {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final int color;
        private Shader shader;

        GlowView(Context context, int color) {
            super(context);
            this.color = color;
        }

        @Override
        protected void onSizeChanged(int w, int h, int oldw, int oldh) {
            super.onSizeChanged(w, h, oldw, oldh);
            int radius = Math.max(w, h) / 2;
            shader = new RadialGradient(w / 2f, h / 2f, radius,
                    new int[]{color, (color & 0x00FFFFFF) | 0x80000000, 0x00000000},
                    new float[]{0f, 0.45f, 1f}, Shader.TileMode.CLAMP);
            paint.setShader(shader);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            canvas.drawCircle(getWidth() / 2f, getHeight() / 2f,
                    Math.max(getWidth(), getHeight()) / 2f, paint);
        }
    }

    private static void show(Activity activity, ViewGroup parent) {
        boolean dark = Theme.isCurrentThemeDark();
        int bgColor = dark ? 0xFF0E1116 : 0xFFF6F8FC;
        int textColor = dark ? 0xFFF2F5FA : 0xFF16202E;

        FrameLayout overlay = new FrameLayout(activity);
        overlay.setBackgroundColor(bgColor);
        overlay.setClickable(true);

        FrameLayout center = new FrameLayout(activity);
        center.setClipChildren(false);
        center.setClipToPadding(false);
        FrameLayout.LayoutParams centerLp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        centerLp.gravity = Gravity.CENTER;
        overlay.addView(center, centerLp);

        int glowSize = AndroidUtilities.dp(220);
        GlowView glow = new GlowView(activity, dark ? 0xFF3D6BE0 : 0xFF6F96F0);
        glow.setAlpha(0f);
        glow.setScaleX(0.4f);
        glow.setScaleY(0.4f);
        FrameLayout.LayoutParams glowLp = new FrameLayout.LayoutParams(glowSize, glowSize);
        glowLp.gravity = Gravity.CENTER_HORIZONTAL | Gravity.TOP;
        glowLp.topMargin = AndroidUtilities.dp(-30);
        center.addView(glow, glowLp);

        LinearLayout column = new LinearLayout(activity);
        column.setOrientation(LinearLayout.VERTICAL);
        column.setGravity(Gravity.CENTER_HORIZONTAL);
        FrameLayout.LayoutParams columnLp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        columnLp.gravity = Gravity.CENTER_HORIZONTAL | Gravity.TOP;
        center.addView(column, columnLp);

        int logoSize = AndroidUtilities.dp(96);
        ImageView logo = new ImageView(activity);
        logo.setImageResource(R.drawable.morow_logo);
        logo.setScaleX(0.55f);
        logo.setScaleY(0.55f);
        logo.setAlpha(0f);
        LinearLayout.LayoutParams logoLp = new LinearLayout.LayoutParams(logoSize, logoSize);
        logoLp.topMargin = AndroidUtilities.dp(20);
        column.addView(logo, logoLp);

        TextView name = new TextView(activity);
        name.setText(R.string.AppName);
        name.setTextColor(textColor);
        name.setTypeface(AndroidUtilities.getTypeface(AndroidUtilities.TYPEFACE_ROBOTO_MEDIUM));
        name.setTextSize(TypedValue.COMPLEX_UNIT_DIP, 22);
        name.setLetterSpacing(0.02f);
        name.setAlpha(0f);
        LinearLayout.LayoutParams nameLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        nameLp.topMargin = AndroidUtilities.dp(16);
        column.addView(name, nameLp);

        parent.addView(overlay, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        ObjectAnimator logoScaleX = ObjectAnimator.ofFloat(logo, View.SCALE_X, 0.55f, 1f);
        ObjectAnimator logoScaleY = ObjectAnimator.ofFloat(logo, View.SCALE_Y, 0.55f, 1f);
        ObjectAnimator logoAlpha = ObjectAnimator.ofFloat(logo, View.ALPHA, 0f, 1f);
        OvershootInterpolator overshoot = new OvershootInterpolator(1.6f);
        logoScaleX.setInterpolator(overshoot);
        logoScaleY.setInterpolator(overshoot);
        logoAlpha.setInterpolator(new DecelerateInterpolator());
        logoScaleX.setDuration(700);
        logoScaleY.setDuration(700);
        logoAlpha.setDuration(450);

        ObjectAnimator glowAlpha = ObjectAnimator.ofFloat(glow, View.ALPHA, 0f, 0.85f);
        ObjectAnimator glowScaleX = ObjectAnimator.ofFloat(glow, View.SCALE_X, 0.4f, 1.25f);
        ObjectAnimator glowScaleY = ObjectAnimator.ofFloat(glow, View.SCALE_Y, 0.4f, 1.25f);
        DecelerateInterpolator decelerate = new DecelerateInterpolator(1.5f);
        glowAlpha.setInterpolator(decelerate);
        glowScaleX.setInterpolator(decelerate);
        glowScaleY.setInterpolator(decelerate);
        glowAlpha.setDuration(900);
        glowScaleX.setDuration(900);
        glowScaleY.setDuration(900);

        ObjectAnimator nameAlpha = ObjectAnimator.ofFloat(name, View.ALPHA, 0f, 1f);
        nameAlpha.setStartDelay(300);
        nameAlpha.setDuration(500);
        nameAlpha.setInterpolator(new DecelerateInterpolator());

        Animator[] animators = {logoScaleX, logoScaleY, logoAlpha, glowAlpha, glowScaleX, glowScaleY, nameAlpha};
        for (Animator a : animators) {
            a.start();
        }

        ValueAnimator hold = ValueAnimator.ofFloat(0f, 1f);
        hold.setDuration(INTRO_DURATION);
        hold.addListener(new AnimatorListenerAdapter() {
            @Override
            public void onAnimationEnd(Animator animation) {
                ObjectAnimator fadeOut = ObjectAnimator.ofFloat(overlay, View.ALPHA, 1f, 0f);
                fadeOut.setDuration(FADE_OUT_DURATION);
                fadeOut.setInterpolator(new DecelerateInterpolator());
                fadeOut.addListener(new AnimatorListenerAdapter() {
                    @Override
                    public void onAnimationEnd(Animator animation) {
                        if (overlay.getParent() == parent) {
                            parent.removeView(overlay);
                        }
                    }
                });
                fadeOut.start();
            }
        });
        hold.start();
    }
}
