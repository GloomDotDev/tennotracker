# Trunk runs this after a release build. It adds the content security policy to index.html, allowing
# exactly the inline scripts that are in the page (their fingerprints change with every build).
import base64, hashlib, os, pathlib, re

if os.environ.get("TRUNK_PROFILE") == "release":
    page = pathlib.Path(os.environ["TRUNK_STAGING_DIR"], "index.html")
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
