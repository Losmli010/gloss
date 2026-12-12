"""标准原件取回脚本的单测：直链下载与指纹拒绝、附件页按指纹认候选、人工
取回缺件只报不罚、在场件指纹一致不再下载、方案白名单拒走其他协议。

夹具不读真原件：被下载的文档是几行字节的替身，服务用标准库的临时线程服务
在本机回环地址上现起，登记表与缓存目录都写在临时目录里。
"""

from __future__ import annotations

import hashlib
import http.server
import threading
from pathlib import Path

import fetch_standards
import pytest

BODY = b"%PDF-1.4 fixture bytes for the fetch gate\n"
OTHER = b"%PDF-1.4 a different candidate that must not be placed\n"
DIGEST = hashlib.sha256(BODY).hexdigest()

PAGE = (
    "<html><body>"
    '<a href="/files/other.pdf">候选之外的一份</a>'
    '<a href="/files/doc.pdf">候选之内的一份</a>'
    '<a href="/about.html">不是文档的链接</a>'
    '<a href="/system/download.jsp?wbfileid=11803055">替身文档.pdf</a>'
    "</body></html>"
)


class _Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self) -> None:  # noqa: N802 — 基类定名
        if self.path == "/files/doc.pdf":
            self._serve(BODY)
        elif self.path == "/files/other.pdf":
            self._serve(OTHER)
        elif self.path == "/system/download.jsp" or self.path.startswith("/system/download.jsp?"):
            self._serve(BODY)
        elif self.path == "/page.htm":
            self._serve(PAGE.encode("utf-8"))
        else:
            self.send_error(404)

    def _serve(self, body: bytes) -> None:
        self.send_response(200)
        self.send_header("Content-Type", "application/octet-stream")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args) -> None:
        pass


@pytest.fixture()
def server() -> str:
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), _Handler)
    thread = threading.Thread(target=srv.serve_forever, daemon=True)
    thread.start()
    yield "http://127.0.0.1:%d" % srv.server_address[1]
    srv.shutdown()
    srv.server_close()


def write_registry(root: Path, rows: list[dict]) -> str:
    lines = []
    for row in rows:
        section = "standards" if row.pop("_section", "standards") == "standards" else "text_source"
        lines.append("[[%s]]" % section)
        for key, value in row.items():
            if isinstance(value, int):
                lines.append("%s = %d" % (key, value))
            else:
                lines.append('%s = "%s"' % (key, value))
    path = root / "registry.toml"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return str(path)


def run(registry: str, cache: Path, *extra: str) -> int:
    return fetch_standards.main(["--registry", registry, "--cache", str(cache), *extra])


def placed(cache: Path, key: str, file: str) -> Path:
    return cache / key / file


def test_direct_download_is_placed_and_verified(server: str, tmp_path: Path) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "key": "cyt154",
                "file": "cyt154-2017.pdf",
                "sha256": DIGEST,
                "fetch": "direct",
                "url": server + "/files/doc.pdf",
            }
        ],
    )
    assert run(registry, tmp_path / "cache") == 0
    assert placed(tmp_path / "cache", "cyt154", "cyt154-2017.pdf").read_bytes() == BODY


def test_digest_mismatch_is_rejected_and_not_placed(server: str, tmp_path: Path) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "key": "cyt154",
                "file": "cyt154-2017.pdf",
                "sha256": "f" * 64,
                "fetch": "direct",
                "url": server + "/files/doc.pdf",
            }
        ],
    )
    assert run(registry, tmp_path / "cache") == 1
    assert not placed(tmp_path / "cache", "cyt154", "cyt154-2017.pdf").exists()


def test_attachment_page_picks_the_candidate_by_digest(server: str, tmp_path: Path) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "key": "gb3100",
                "file": "gb3100-1993.pdf",
                "sha256": DIGEST,
                "fetch": "attachment-page",
                "url": server + "/page.htm",
            }
        ],
    )
    assert run(registry, tmp_path / "cache") == 0
    assert placed(tmp_path / "cache", "gb3100", "gb3100-1993.pdf").read_bytes() == BODY


def test_attachment_page_without_match_fails(server: str, tmp_path: Path) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "key": "gb3100",
                "file": "gb3100-1993.pdf",
                "sha256": "0" * 64,
                "fetch": "attachment-page",
                "url": server + "/page.htm",
            }
        ],
    )
    assert run(registry, tmp_path / "cache") == 1
    assert not placed(tmp_path / "cache", "gb3100", "gb3100-1993.pdf").exists()


def test_manual_missing_is_reported_without_failure(
    tmp_path: Path, capsys: pytest.CaptureFixture
) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "key": "gbt15834",
                "file": "gbt15834-2011.pdf",
                "sha256": DIGEST,
                "fetch": "manual",
                "url": "https://detail.example/entry",
            }
        ],
    )
    assert run(registry, tmp_path / "cache") == 0
    err = capsys.readouterr().err
    assert "gbt15834" in err and "manual retrieval missing" in err


def test_manual_present_with_matching_digest_passes(tmp_path: Path) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "key": "gbt15834",
                "file": "gbt15834-2011.pdf",
                "sha256": DIGEST,
                "fetch": "manual",
                "url": "https://detail.example/entry",
            }
        ],
    )
    dest = placed(tmp_path / "cache", "gbt15834", "gbt15834-2011.pdf")
    dest.parent.mkdir(parents=True)
    dest.write_bytes(BODY)
    assert run(registry, tmp_path / "cache") == 0


def test_manual_wrong_digest_is_a_failure(tmp_path: Path) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "key": "gbt15834",
                "file": "gbt15834-2011.pdf",
                "sha256": DIGEST,
                "fetch": "manual",
                "url": "https://detail.example/entry",
            }
        ],
    )
    dest = placed(tmp_path / "cache", "gbt15834", "gbt15834-2011.pdf")
    dest.parent.mkdir(parents=True)
    dest.write_bytes(OTHER)
    assert run(registry, tmp_path / "cache") == 1


def test_matching_present_file_is_kept_without_download(server: str, tmp_path: Path) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "key": "cyt154",
                "file": "cyt154-2017.pdf",
                "sha256": DIGEST,
                "fetch": "direct",
                "url": server + "/files/doc.pdf",
            }
        ],
    )
    dest = placed(tmp_path / "cache", "cyt154", "cyt154-2017.pdf")
    dest.parent.mkdir(parents=True)
    dest.write_bytes(BODY)
    assert run(registry, tmp_path / "cache") == 0
    assert dest.read_bytes() == BODY


def test_check_mode_reports_missing_without_network(tmp_path: Path) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "key": "cyt154",
                "file": "cyt154-2017.pdf",
                "sha256": DIGEST,
                "fetch": "direct",
                "url": "http://127.0.0.1:1/files/doc.pdf",
            }
        ],
    )
    assert run(registry, tmp_path / "cache", "--check") == 1


def test_foreign_scheme_is_rejected_without_request(tmp_path: Path) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "key": "cyt154",
                "file": "cyt154-2017.pdf",
                "sha256": DIGEST,
                "fetch": "direct",
                "url": "ftp://example.invalid/doc.pdf",
            }
        ],
    )
    assert run(registry, tmp_path / "cache") == 1
    assert not placed(tmp_path / "cache", "cyt154", "cyt154-2017.pdf").exists()


def test_text_source_rows_are_fetched_like_direct(server: str, tmp_path: Path) -> None:
    registry = write_registry(
        tmp_path,
        [
            {
                "_section": "text_source",
                "key": "ucd-nameslist",
                "file": "NamesList.txt",
                "sha256": DIGEST,
                "url": server + "/files/doc.pdf",
            }
        ],
    )
    assert run(registry, tmp_path / "cache") == 0
    assert placed(tmp_path / "cache", "ucd-nameslist", "NamesList.txt").read_bytes() == BODY


def test_missing_registry_fails_closed(tmp_path: Path) -> None:
    assert run(str(tmp_path / "nowhere.toml"), tmp_path / "cache") == 3


def test_page_links_filter_and_join() -> None:
    base = "https://mirror.example/dir/page.htm"
    body = (
        '<a href="doc.pdf">相对链接</a>'
        '<a href="https://other.example/x.pdf">绝对链接</a>'
        '<a href="#anchor">页内锚点</a>'
        '<a href="notes.txt">文本件</a>'
        '<a href="/system/download.jsp?wbfileid=3">端点式地址.pdf</a>'
        '<a href="/about.html">锚文本无后缀</a>'
    ).encode("utf-8")
    links = fetch_standards.page_links(base, body)
    assert links == [
        "https://mirror.example/dir/doc.pdf",
        "https://other.example/x.pdf",
        "https://mirror.example/dir/notes.txt",
        "https://mirror.example/system/download.jsp?wbfileid=3",
    ]
