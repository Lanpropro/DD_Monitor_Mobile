"""同步 Qt 界面图标。只读源码中的常量，不加载桌面应用。"""
import argparse
import ast
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEST = ROOT / "gpui/assets/desktop"


def fragments(source, variable, names):
    module = ast.parse(source.read_text(encoding="utf-8-sig"))
    table = next(node.value for node in module.body if isinstance(node, ast.Assign)
                 and getattr(node.targets[0], "id", "") == variable)
    values = {ast.literal_eval(key): value for key, value in zip(table.keys, table.values)}
    return {key: ast.literal_eval(values[key]) for key in names.split()}


def assets(desktop):
    ddm = desktop / "ddm"
    paths = fragments(ddm / "sidebar_navigation.py", "PATHS",
                      "copy eye follow functions layout settings tv "
                      "open_folder search plus replace edit reset more import_follows multiselect "
                      "filter_all pin rename external_link close")
    paths.update(fragments(ddm / "settings_navigation.py", "ICONS",
                           "wall playback storage diagnostics appearance streamer_defaults"))
    yield "navigation.json", json.dumps(paths, indent=2) + "\n"
    for name in ("tabler-reload.svg", "lucide-message-square-text.svg"):
        yield name, (ddm / "assets" / name).read_text(encoding="utf-8")
    for name in ("LICENSE", "volume-2.svg", "volume-x.svg", "maximize.svg", "minimize.svg",
                 "message-square-off.svg", "history.svg", "settings.svg"):
        yield name, (desktop / "dev/control_library/lucide" / name).read_text(encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("desktop", type=Path, nargs="?", default=ROOT.parent / "DD_Monitor_CE")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    for filename, content in assets(args.desktop):
        path = DEST / filename
        if args.check:
            if path.read_text(encoding="utf-8") != content:
                raise SystemExit(f"Desktop resource mismatch: {filename}")
        else:
            DEST.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="utf-8", newline="\n")
