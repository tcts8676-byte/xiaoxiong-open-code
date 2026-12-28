"""Choose the next stable, complete upstream release. No checkout or publication here."""
import json, os, pathlib, re, subprocess

def gh(path):
    return json.loads(subprocess.check_output(['gh', 'api', path]))

def number(tag):
    assert re.fullmatch(r'v\d+\.\d+\.\d+', tag), tag
    return tuple(map(int, tag[1:].split('.')))

repo = os.environ['GITHUB_REPOSITORY']
current = 'v' + pathlib.Path('xiao/version').read_text().strip()
base = number(current)
offset = 1
available = {}
while True:
    items = gh(f'repos/anomalyco/opencode/releases?per_page=30&page={offset}')
    for r in items:
        tag = r['tag_name']
        if r['draft'] or r['prerelease'] or not re.fullmatch(r'v\d+\.\d+\.\d+', tag):
            continue
        for asset in r['assets']:
            if asset['name'] == 'opencode-desktop-mac-arm64.zip':
                available[number(tag)] = (tag, asset['digest'])
    if base in available or len(items) < 30:
        break
    offset += 1

published = {x['tag_name'] for x in gh(f'repos/{repo}/releases?per_page=100') if not x['draft']}
build = 1
target = base
if os.environ.get('REBUILD') == 'true' and current in published:
    build = 1 + max([1] + [int(t.split('.')[-1]) for t in published if re.fullmatch(re.escape(current)+r'-xiao\.\d+',t)])
elif current in published:
    newer = sorted(v for v in available if v > base)
    if not newer:
        print('Already current:', current)
        raise SystemExit
    target = newer[0]
tag, digest = available[target]
assert re.fullmatch(r'sha256:[0-9a-f]{64}', digest)
release = tag if build == 1 else f'{tag}-xiao.{build}'
with open(os.environ['GITHUB_OUTPUT'], 'a') as out:
    for key, value in dict(version=tag[1:], build=build, tag=release, digest=digest[7:]).items():
        print(f'{key}={value}', file=out)
print('Selected', release)
