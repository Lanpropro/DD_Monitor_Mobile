package io.github.lanpropro.ddmonitor.gpui;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.os.SystemClock;
import android.view.View;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import org.json.JSONObject;

// A transparent child of this session's clip. Never draws the video or intercepts input.
final class CommentLayer extends View {
    private static final class Line {
        String text;
        float width, baseline;
        int color;
        long start;
    }

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final List<Line> lines = new ArrayList<>();
    private final long[] lanes = new long[12];
    private int duration, density, opacity, coverage;
    private boolean outline, shadow;
    private float lineHeight;

    CommentLayer(Context context) {
        super(context);
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        setClickable(false);
    }

    void configure(JSONObject style, float scale) {
        clear();
        float dp = getResources().getDisplayMetrics().density;
        String font = style.optString("font");
        boolean bold = style.optBoolean("bold",true);
        Typeface face = "mono".equals(font) ? Typeface.MONOSPACE :
            "serif".equals(font) ? Typeface.SERIF : Typeface.SANS_SERIF;
        paint.setTypeface(Typeface.create(face,bold?Typeface.BOLD:Typeface.NORMAL));
        paint.setTextSize(dp*style.optInt("size",20)*(style.optBoolean("scale",true)?scale:1));
        paint.setStrokeWidth(Math.max(2,paint.getTextSize()*.105f));
        lineHeight = paint.getFontSpacing() + dp*3;
        outline = style.optBoolean("outline",true);
        shadow = style.optBoolean("shadow",true);
        duration = Math.max(3000,style.optInt("seconds",8)*1000);
        density = Math.max(1,Math.min(lanes.length,style.optInt("density",6)));
        coverage = style.optInt("area",50);
        opacity = style.optInt("opacity",90)*255/100;
    }

    void clear() {
        lines.clear();
        java.util.Arrays.fill(lanes,0L);
        invalidate();
    }

    @Override protected void onSizeChanged(int w, int h, int oldW, int oldH) { clear(); }

    void add(BiliPackets.Message m, boolean highlight, long now) {
        int w = getWidth(), h = getHeight();
        if (w<=1 || h<=1 || lineHeight<=0 || lines.size()>=48) return;
        int rows = Math.min(density,Math.max(1,(int)((h*.01f*coverage)/lineHeight)));
        int lane = 0;
        for (int i=1; i<rows; i++) if (lanes[i] < lanes[lane]) lane = i;
        if (lanes[lane]>now) return;
        Line line = new Line();
        line.text = m.text;
        line.color = highlight ? 0xffffd666 : m.moderator ? 0xff85e9ff : 0xffffffff;
        line.width = paint.measureText(line.text);
        line.start = now;
        line.baseline = lane*lineHeight - paint.ascent() + lineHeight*.1f;
        // All lines move at the same speed so shorter messages cannot overtake longer ones.
        lanes[lane] = now + (long)((line.width+lineHeight)*duration/w);
        lines.add(line);
        postInvalidateOnAnimation();
    }

    @Override protected void onDraw(Canvas canvas) {
        long now = SystemClock.elapsedRealtime();
        for (Iterator<Line> it=lines.iterator(); it.hasNext();) {
            Line line = it.next();
            float left = getWidth() * (1f - (now-line.start)/(float)duration);
            if (left < -line.width || now-line.start>duration*3L) {
                it.remove();
                continue;
            }
            if (shadow) paint.setShadowLayer(3,2,2,0x9a000000);
            else paint.clearShadowLayer();
            if (outline) {
                paint.setStyle(Paint.Style.STROKE);
                paint.setColor(0xff11131a);
                paint.setAlpha(opacity);
                canvas.drawText(line.text,left,line.baseline,paint);
            }
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(line.color);
            paint.setAlpha(opacity);
            canvas.drawText(line.text,left,line.baseline,paint);
        }
        if (!lines.isEmpty()) postInvalidateOnAnimation();
    }
}
