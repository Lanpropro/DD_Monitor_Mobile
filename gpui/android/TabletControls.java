package io.github.lanpropro.ddmonitor.gpui;

import android.app.AlertDialog;
import android.content.pm.ActivityInfo;
import android.text.InputFilter;
import android.view.WindowManager;
import android.widget.EditText;

final class TabletControls {
    static void prompt(TabletActivity host, int token, org.json.JSONObject request) {
        if (request.has("searchBounds")) {
            search(host, token, request);
            return;
        }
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

    // Place the native IME editor over the GPUI text area only, leaving the toolbar usable.
    private static void search(TabletActivity host, int token, org.json.JSONObject request) {
        org.json.JSONArray bounds = request.optJSONArray("searchBounds");
        android.view.View root = host.findViewById(android.R.id.content);
        int width = bounds.optInt(2), height = bounds.optInt(3);
        if (width <= 0 || height <= 0 || root == null) {
            TabletActivity.signal(0, token, "dismiss");
            return;
        }
        EditText field = new EditText(host);
        field.setSingleLine(true);
        boolean done = request.optBoolean("done");
        field.setImeOptions((done ? android.view.inputmethod.EditorInfo.IME_ACTION_DONE
                                  : android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH)
            | android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        field.setFilters(new InputFilter[]{new InputFilter.LengthFilter(request.optInt("limit", 80))});
        boolean light = request.optBoolean("light");
        field.setBackgroundColor(light ? 0xfffafafe : 0xff2b2e32);
        field.setTextColor(light ? 0xff172333 : 0xfff1f2f5);
        field.setPadding(0, 0, 0, 0);
        field.setTextSize(14);
        field.setText(request.optString("value"));
        if (done) field.selectAll(); else field.setSelection(field.length());
        android.widget.PopupWindow editor = new android.widget.PopupWindow(field, width, height, true);
        editor.setOutsideTouchable(true);
        editor.setBackgroundDrawable(new android.graphics.drawable.ColorDrawable(0));
        if (android.os.Build.VERSION.SDK_INT >= 29) editor.setTouchModal(false);
        editor.setInputMethodMode(android.widget.PopupWindow.INPUT_METHOD_NEEDED);
        editor.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING);
        field.addTextChangedListener(new android.text.TextWatcher() {
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            public void onTextChanged(CharSequence s, int start, int before, int count) {}
            public void afterTextChanged(android.text.Editable value) {
                if (android.view.inputmethod.BaseInputConnection.getComposingSpanStart(value) < 0)
                    TabletActivity.signal(0, token, "search:" + value);
            }
        });
        field.setOnEditorActionListener((v, action, event) -> {
            TabletActivity.signal(0, token, "text:" + field.getText());
            editor.dismiss();
            return true;
        });
        android.view.inputmethod.InputMethodManager keyboard =
            host.getSystemService(android.view.inputmethod.InputMethodManager.class);
        android.view.View.OnLayoutChangeListener resize = (v,l,t,r,b,ol,ot,or,ob) -> {
            if (r-l != or-ol) editor.dismiss();
        };
        editor.setOnDismissListener(() -> {
            root.removeOnLayoutChangeListener(resize);
            keyboard.hideSoftInputFromWindow(root.getWindowToken(), 0);
            TabletActivity.signal(0, token, "dismiss");
        });
        int[] pos = new int[2];
        root.getLocationInWindow(pos);
        editor.showAtLocation(root, android.view.Gravity.TOP | android.view.Gravity.LEFT,
            pos[0] + bounds.optInt(0), pos[1] + bounds.optInt(1));
        root.addOnLayoutChangeListener(resize);
        field.requestFocus();
        field.post(() -> { if (editor.isShowing()) keyboard.showSoftInput(field, 0); });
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
