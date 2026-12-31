package io.github.lanpropro.ddmonitor.gpui;

import android.app.AlertDialog;
import android.content.pm.ActivityInfo;
import android.text.InputFilter;
import android.view.WindowManager;
import android.widget.EditText;

final class TabletControls {
    static void prompt(TabletActivity host, int token, org.json.JSONObject request) {
        EditText field = new EditText(host);
        field.setSingleLine(true);
        field.setHint(request.optString("hint"));
        field.setFilters(new InputFilter[]{new InputFilter.LengthFilter(request.optInt("limit", 256))});
        field.setText(request.optString("value"));
        field.selectAll();
        AlertDialog dialog = new AlertDialog.Builder(host).setTitle(request.optString("title"))
            .setView(field).setNegativeButton("取消", null)
            .setPositiveButton(request.optString("submit", "确定"), (d, which) ->
                TabletActivity.signal(0, token, "text:" + field.getText().toString().trim()))
            .create();
        dialog.setOnDismissListener(d -> TabletActivity.signal(0, token, "dismiss"));
        dialog.setOnShowListener(d -> {
            field.requestFocus();
            field.setOnEditorActionListener((v, action, event) -> {
                dialog.getButton(AlertDialog.BUTTON_POSITIVE).performClick();
                return true;
            });
        });
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
        dialog.show();
    }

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
