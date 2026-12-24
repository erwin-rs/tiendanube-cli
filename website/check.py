"""Check pages and command coverage. Optionally test every alias with synthetic CLI dry runs."""
from pathlib import Path
import json
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from html.parser import HTMLParser
from urllib.parse import urljoin, urlsplit
from xml.etree.ElementTree import parse
import os

root = Path('docs')
base = 'https://erwin-rs.github.io/tiendanube-cli/'
pages = {base + path.parent.relative_to(root).as_posix().replace('.', '') + ('/' if path.parent != root else ''): path for path in root.rglob('index.html')}
assert set(pages) == {e.text for e in parse(root/'sitemap.xml').findall('.//{*}loc')}
titles, descriptions = set(), set()
catalog = json.loads((root/'catalog.json').read_text())
schemas = catalog['tools']
commands = {t['command'] for t in schemas}
assert len(commands) == len(schemas)
assert {t['name'] for t in schemas} == {t['name'] for t in json.loads(Path('src/data/mcp_contract.json').read_text())['tools']}

class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.tags = []
    def handle_starttag(self, tag, attrs):
        self.tags.append((tag, dict(attrs)))

for url, path in pages.items():
    text = path.read_text()
    parser = Page()
    parser.feed(text)
    tags = parser.tags
    assert sum(tag=='h1' for tag,_ in tags) == 1, url
    assert [a['href'] for tag,a in tags if tag=='link' and a.get('rel')=='canonical'] == [url]
    titles.add(re.search(r'<title>(.+?)</title>', text)[1])
    descriptions.update(a['content'] for tag,a in tags if tag=='meta' and a.get('name')=='description')
    data = json.loads(re.search(r'<script type="application/ld\+json">(.+?)</script>', text)[1])
    assert any(item.get('url')==url for item in data['@graph'])
    assert any(item.get('softwareVersion') == catalog['version'] for item in data['@graph']), url
    ids = [a['id'] for tag,a in tags if 'id' in a]
    assert len(ids)==len(set(ids))
    if 'comandos/' in url:
        assert commands <= set(ids)
    for tag,attrs in tags:
        if 'data-source' in attrs:
            assert attrs['data-source'] in ids
        link = attrs.get('href') or attrs.get('src')
        if not link:
            continue
        if link.startswith('#'):
            assert link[1:] in ids
        target = urljoin(url,link)
        if target.startswith(base):
            local = root / urlsplit(target[len(base):]).path
            assert (local / 'index.html' if local.is_dir() else local).is_file(), (url,target)
assert len(titles)==len(descriptions)==len(pages)
print(f'{len(pages)} pages with unique metadata, working internal links and {len(commands)} commands')

if len(sys.argv)>1:
    cli = Path(sys.argv[1]).resolve()
    samples = json.loads(Path('website/dry-run-inputs.json').read_text())
    assert set(samples) == commands
    with TemporaryDirectory() as tmp:
        version_info = json.loads(subprocess.check_output([cli, '--version', '--json'], cwd=tmp))
        assert version_info['version'] == catalog['version']
        assert version_info['generator_version'] == '0.6.0'
        operations = json.loads(subprocess.check_output([cli, 'schema', '--full'], cwd=tmp, env={**os.environ,'TIENDANUBE_MCP_HOME':tmp}))
        assert {entry['command']:entry['destructive'] for entry in operations} == {t['command']:t['destructive'] for t in schemas}
        methods = {e['name']:e['method'] for e in json.loads(Path('src/data/endpoints.json').read_text())}
        for t in schemas:
            if t['name'] in methods:
                assert t['destructive'] == (methods[t['name']] != 'GET'), t['name']
        for command, values in samples.items():
            result = subprocess.run([cli, command, '--stdin', '--dry-run'], cwd=tmp,
                input=json.dumps(values), capture_output=True, text=True, timeout=10,
                env={**os.environ,'TIENDANUBE_MCP_HOME':tmp})
            assert result.returncode == 0 and json.loads(result.stdout)['dry_run'], command
            plan = json.loads(result.stdout)
            assert plan['backend'] == 'native' and plan['command'] == command, command
    print(f'{len(samples)} CLI dry runs passed')
