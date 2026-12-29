# Trunk runs this after a release build. It adds the content security policy to index.html, allowing
# exactly the inline scripts that are in the page (their fingerprints change with every build), and then
# writes the service worker with the list of files to keep for offline use.
import base64, hashlib, json, os, pathlib, re

if os.environ.get("TRUNK_PROFILE") == "release":
    staging = pathlib.Path(os.environ["TRUNK_STAGING_DIR"])
    page = staging / "index.html"
    html = page.read_text(encoding="utf-8")
    scripts = re.findall(r"<script\b[^>]*>(.*?)</script>", html, re.S)
    hashes = " ".join("'sha256-%s'" % base64.b64encode(hashlib.sha256(s.encode()).digest()).decode() for s in scripts)
    policy = "; ".join([
        "default-src 'self'",
        f"script-src 'self' 'wasm-unsafe-eval' {hashes}",
        "style-src 'self' 'unsafe-inline'",
        "img-src 'self' data:",
        "font-src 'self'",
        "connect-src 'self' https://api.warframestat.us https://raw.githubusercontent.com",
        "object-src 'none'",
        "base-uri 'none'",
        "form-action 'none'",
    ])
    meta = f'<meta http-equiv="Content-Security-Policy" content="{policy}" />'
    html, found = re.subn(r'<meta charset="utf-8"\s*/?>', lambda m: m[0] + "\n  " + meta, html, count=1)
    assert scripts and found, "index.html is not laid out as expected"
    page.write_text(html, encoding="utf-8")

    # The page itself is kept under "./", the address it is opened by.
    files = sorted(p.relative_to(staging).as_posix() for p in staging.rglob("*")
                   if p.is_file() and not p.name.startswith(".") and p.name not in ("index.html", "sw.js"))
    worker = pathlib.Path(__file__).with_name("sw.js").read_text(encoding="utf-8")
    # A fingerprint of everything kept, so that each release gets its own cache.
    seen = hashlib.sha256(worker.encode())
    for name in ["index.html", *files]:
        seen.update(name.encode() + b"\0" + (staging / name).read_bytes() + b"\0")
    worker = worker.replace('"__VERSION__"', json.dumps(seen.hexdigest()[:16])).replace("__FILES__", json.dumps(["./", *files]))
    assert "__" not in worker, "sw.js is not laid out as expected"
    (staging / "sw.js").write_text(worker, encoding="utf-8")
