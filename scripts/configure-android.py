"""Apply local network (Android 17+) and microphone permissions to the generated Tauri project."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "src-tauri/gen/android/app/src/main"


def insert_once(path: Path, anchor: str, addition: str) -> None:
    text = path.read_text()
    if addition in text:
        return
    if text.count(anchor) != 1:
        raise SystemExit(f"Unexpected generated template: {path}")
    path.write_text(text.replace(anchor, anchor + addition, 1))


insert_once(
    ROOT / "AndroidManifest.xml",
    '    <uses-permission android:name="android.permission.INTERNET" />',
    '\n    <uses-permission android:name="android.permission.ACCESS_LOCAL_NETWORK" />'
    '\n    <uses-permission android:name="android.permission.RECORD_AUDIO" />'
    '\n    <uses-permission android:name="android.permission.MODIFY_AUDIO_SETTINGS" />',
)
activities = list(ROOT.rglob("MainActivity.kt"))
if len(activities) != 1:
    raise SystemExit("Expected a single generated MainActivity.kt; run tauri android init")
insert_once(
    activities[0],
    "    super.onCreate(savedInstanceState)",
    '''
    if (android.os.Build.VERSION.SDK_INT >= 37 && savedInstanceState == null &&
        checkSelfPermission("android.permission.ACCESS_LOCAL_NETWORK") != android.content.pm.PackageManager.PERMISSION_GRANTED) {
      requestPermissions(arrayOf("android.permission.ACCESS_LOCAL_NETWORK"), 9027)
    }''',
)
