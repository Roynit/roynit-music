"""Record the evidence shown under "Độ tin cậy" on the Roynit library page for one published release.

Run after publish-cloudflare.py / publish-android.py:
  py -3 scripts/trust.py --config <roynit-library>/wrangler.jsonc --slug roynit-music-android --file dist/android/Roy-Music-Android-0.3.3.apk \
     --vt "Roy-Music-Android-0.3.3.apk|https://www.virustotal.com/gui/file/<sha256>|0/70"
Only facts read from the real file go in: hash, APK signer and permissions.
VirusTotal: pass --scan to upload the file and wait for the verdict (free API key in env VT_API_KEY; uploads are public),
or pass finished links by hand with --vt.
"""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
import uuid

# Why each permission is there, checked against android/app/src/main (Updater.kt, ChatScreen.kt, ChatMedia.kt, LiveService.kt).
WHY = {
    "INTERNET": "phát nhạc trực tuyến, đồng bộ thư viện và trò chuyện",
    "ACCESS_NETWORK_STATE": "biết có mạng hay không",
    "FOREGROUND_SERVICE": "giữ nhạc phát khi tắt màn hình",
    "FOREGROUND_SERVICE_MEDIA_PLAYBACK": "giữ nhạc phát khi tắt màn hình",
    "WAKE_LOCK": "không để máy ngủ giữa chừng khi đang phát",
    "POST_NOTIFICATIONS": "thông báo bài đang phát và tin nhắn bạn bè",
    "RECORD_AUDIO": "chỉ dùng khi bạn ghi tin nhắn thoại trong trò chuyện",
    "READ_MEDIA_IMAGES": "chỉ dùng khi bạn chọn ảnh để gửi trong trò chuyện",
    "READ_EXTERNAL_STORAGE": "chọn ảnh để gửi trong trò chuyện (Android 12 trở xuống)",
    "FOREGROUND_SERVICE_SPECIAL_USE": "chờ tin nhắn mới của bạn bè khi đóng ứng dụng",
    "REQUEST_IGNORE_BATTERY_OPTIMIZATIONS": "xin bỏ tối ưu pin để nhận tin nhắn khi đóng ứng dụng",
    "RECEIVE_BOOT_COMPLETED": "bật lại việc chờ tin nhắn sau khi khởi động máy",
    "REQUEST_INSTALL_PACKAGES": "cài bản cập nhật ngay trong ứng dụng",
}


BUILD_TOOLS = Path(os.environ.get("ANDROID_BUILD_TOOLS", ""))  # e.g. C:/Users/<you>/AppData/Local/Android/Sdk/build-tools/35.0.0


def sdk_tool(name, *argv):
    """apksigner runs from its jar (needs java on PATH), aapt2 as a plain exe."""
    if not BUILD_TOOLS.parts:
        raise SystemExit("Set ANDROID_BUILD_TOOLS or pass --build-tools to a folder holding aapt2.exe and lib/apksigner.jar")
    program = ["java", "-jar", str(BUILD_TOOLS / "lib" / "apksigner.jar")] if name == "apksigner" else [str(BUILD_TOOLS / name)]
    return subprocess.check_output(program + [str(a) for a in argv], text=True, encoding="utf-8")


def apk_facts(path, permissions):
    out = sdk_tool("apksigner", "verify", "--verbose", "--print-certs", path.resolve())
    if "Verifies" not in out:
        raise SystemExit("APK signature does not verify")
    signer = re.search(r"Signer #1 certificate SHA-256 digest: ([0-9a-f]{64})", out).group(1)
    if not permissions:
        return signer, None
    badging = sdk_tool("aapt2.exe", "dump", "badging", path.resolve())
    names = re.findall(r"uses-permission: name='android\.permission\.([A-Z_]+)'", badging)
    unknown = [n for n in names if n not in WHY]
    if unknown:
        raise SystemExit("Add a reason for new permission(s) before publishing: " + ", ".join(unknown))
    return signer, [{"name": n, "why": WHY[n]} for n in names]


VT = "https://www.virustotal.com/api/v3"


def vt_result(stats):
    """'2/70' = engines that flag it / engines that gave a verdict (timeouts and unsupported types are not counted)."""
    flagged = stats.get("malicious", 0) + stats.get("suspicious", 0)
    return "%d/%d" % (flagged, flagged + stats.get("harmless", 0) + stats.get("undetected", 0))


def vt_call(url, key, body=None, headers=None):
    for attempt in range(4):
        request = urllib.request.Request(url, data=body, headers={"x-apikey": key, **(headers or {})})
        try:
            with urllib.request.urlopen(request, timeout=600) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            if error.code == 404:
                return None
            if error.code == 429 and attempt < 3:  # free keys: 4 requests a minute
                time.sleep(65)
                continue
            raise SystemExit("VirusTotal said %s: %s" % (error.code, error.read().decode("utf-8", "replace")[:300]))


def vt_scan(path, sha256):
    key = os.environ.get("VT_API_KEY")
    if not key:
        raise SystemExit("Set VT_API_KEY (free key from your VirusTotal account) to use --scan")
    known = vt_call(VT + "/files/" + sha256, key)
    if known:  # someone already scanned these exact bytes; reuse the report instead of uploading again
        return vt_result(known["data"]["attributes"]["last_analysis_stats"])
    boundary = uuid.uuid4().hex
    body = (("--%s\r\nContent-Disposition: form-data; name=\"file\"; filename=\"%s\"\r\n\r\n" % (boundary, path.name)).encode()
            + path.read_bytes() + ("\r\n--%s--\r\n" % boundary).encode())
    # Files over 32 MB must go to a one-time upload address.
    target = VT + "/files" if len(body) < 32 * 1024 * 1024 else vt_call(VT + "/files/upload_url", key)["data"]
    analysis = vt_call(target, key, body, {"Content-Type": "multipart/form-data; boundary=" + boundary})["data"]["id"]
    for _ in range(60):  # free keys allow 4 requests a minute, so poll slowly
        time.sleep(20)
        report = vt_call(VT + "/analyses/" + analysis, key)["data"]["attributes"]
        if report["status"] == "completed":
            return vt_result(report["stats"])
    raise SystemExit("VirusTotal has not finished scanning; rerun later (the file is already uploaded)")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--config", required=True, type=Path)
    parser.add_argument("--slug", required=True)
    parser.add_argument("--file", required=True, type=Path)
    parser.add_argument("--version", help="defaults to the version found in the file name")
    parser.add_argument("--build-tools", type=Path, help="Android SDK build-tools folder (apksigner, aapt2)")
    parser.add_argument("--source", help="link to the app's source code, if public")
    parser.add_argument("--permissions", action="store_true", help="list Android permissions with the reasons in WHY (Roy Music's own)")
    parser.add_argument("--scan", action="store_true", help="upload to VirusTotal (public) and record the verdict")
    parser.add_argument("--vt", action="append", default=[], metavar="FILE|URL|RESULT")
    args = parser.parse_args()
    if args.build_tools:
        global BUILD_TOOLS
        BUILD_TOOLS = args.build_tools
    version = args.version or re.search(r"(\d+\.\d+\.\d+)", args.file.name).group(1)
    data = {"sha256": hashlib.sha256(args.file.read_bytes()).hexdigest(),
            "checked_at": datetime.datetime.now(datetime.timezone.utc).isoformat()}
    if args.source:
        data["source"] = args.source
    if args.file.suffix.lower() == ".apk":
        data["signer"], permissions = apk_facts(args.file, args.permissions)
        if permissions:
            data["permissions"] = permissions
    elif args.file.suffix.lower() == ".exe":
        # Read the real Authenticode state; the page only explains "no certificate" for a file that is really unsigned.
        state = subprocess.check_output(["powershell", "-NoProfile", "-Command", "(Get-AuthenticodeSignature -LiteralPath '%s').Status" % args.file.resolve()],
                                        text=True).strip()
        if state in ("NotSigned", "Valid"):
            data["signed"] = state == "Valid"
    scans = []
    for item in args.vt:
        name, url, *result = item.split("|")
        if not url.startswith("https://www.virustotal.com/"):
            raise SystemExit("VirusTotal link must start with https://www.virustotal.com/")
        scans.append({"file": name, "url": url, "result": result[0] if result else ""})
    if args.scan:
        scans.append({"file": args.file.name, "url": "https://www.virustotal.com/gui/file/" + data["sha256"],
                      "result": vt_scan(args.file, data["sha256"])})
    if scans:
        data["virustotal"] = scans
    sql = ("INSERT INTO trust(app_slug,version,data,updated_at) VALUES ('%s','%s','%s','%s') "
           "ON CONFLICT(app_slug,version) DO UPDATE SET data=excluded.data, updated_at=excluded.updated_at;"
           % (args.slug, version, json.dumps(data, ensure_ascii=False).replace("'", "''"), data["checked_at"]))
    with tempfile.TemporaryDirectory() as folder:
        script = Path(folder) / "trust.sql"
        script.write_text(sql, encoding="utf-8")
        subprocess.check_call([shutil.which("npx"), "--yes", "wrangler", "d1", "execute", "roynit-library", "--remote", "--yes",
                               "--file", str(script), "--config", str(args.config.resolve())])
    print("Recorded evidence for", args.slug, version, data["sha256"])


if __name__ == "__main__":
    main()
