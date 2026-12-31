package io.github.lanpropro.ddmonitor.gpui;

import android.app.AlertDialog;
import android.content.pm.ActivityInfo;
import android.text.InputFilter;
import android.view.WindowManager;
import android.widget.EditText;

final class TabletControls {
    static void apply(TabletActivity host, String command) {
        if (host.isDestroyed() || host.isFinishing()) return;
        if (command.startsWith("name:")) {
            EditText name = new EditText(host);
            name.setSingleLine();
            name.setFilters(new InputFilter[]{new InputFilter.LengthFilter(12)});
            name.setText(command.substring(5));
            name.selectAll();
            new AlertDialog.Builder(host).setTitle("布局名称").setView(name)
                .setNegativeButton("取消", null)
                .setPositiveButton("确定", (dialog, button) -> {
                    String value = name.getText().toString().trim();
                    if (!value.isEmpty()) TabletActivity.signal(0, 0, "name:" + value);
                }).show();
        } else if (command.startsWith("brightness:")) {
            WindowManager.LayoutParams params = host.getWindow().getAttributes();
            params.screenBrightness = Math.max(0.01f,Math.min(1f,Float.parseFloat(command.substring(11))));
            host.getWindow().setAttributes(params);
        } else {
            int mode = "portrait".equals(command) ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
                : "landscape".equals(command) ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                : ActivityInfo.SCREEN_ORIENTATION_FULL_USER;
            if (host.getRequestedOrientation() != mode) host.setRequestedOrientation(mode);
        }
    }
}
