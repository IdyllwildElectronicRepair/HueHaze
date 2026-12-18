"""Link Bluetooth and Accelerate in the generated Xcode project."""

from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[1] / "src-tauri/gen/apple"
project = root / "project.yml"
text = project.read_text()
entries = [f"      - sdk: {name}.framework" for name in ("CoreBluetooth", "Accelerate")]
missing = [entry for entry in entries if entry not in text]
if missing:
    anchor = "      - sdk: CoreGraphics.framework"
    if text.count(anchor) != 1:
        raise SystemExit("Unexpected generated iOS project template")
    project.write_text(text.replace(anchor, "\n".join([anchor, *missing]), 1))
    subprocess.run(["xcodegen", "generate"], cwd=root, check=True)
