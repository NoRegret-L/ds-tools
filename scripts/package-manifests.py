"""Generate package manifests using actual release artifact SHA256 digests."""
import hashlib
import json
import re
import sys
from pathlib import Path


def generate(tag, repo, dist, output):
    if not re.fullmatch(r'v\d+\.\d+\.\d+', tag):
        raise ValueError('Expected a stable vMAJOR.MINOR.PATCH tag')
    if not re.fullmatch(r'[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+', repo):
        raise ValueError('Expected owner/repo')
    version = tag[1:]
    root = f'https://github.com/{repo}'
    base = f'{root}/releases/download/{tag}'

    def digest(name):
        return hashlib.sha256((dist / name).read_bytes()).hexdigest()

    win = f'seekfetch-{tag}-windows-x86_64.exe'
    arm = f'seekfetch-{tag}-macos-aarch64.tar.gz'
    intel = f'seekfetch-{tag}-macos-x86_64.tar.gz'
    formula = f'''class Seekfetch < Formula
  desc "DeepSeek Search/Fetch CLI and MCP server"
  homepage "{root}"
  version "{version}"
  license any_of: ["MIT", "Apache-2.0"]
  depends_on :macos

  on_arm do
    url "{base}/{arm}"
    sha256 "{digest(arm)}"
  end
  on_intel do
    url "{base}/{intel}"
    sha256 "{digest(intel)}"
  end

  def install
    bin.install "seekfetch"
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/seekfetch --version")
  end
end
'''
    manifest = {
        'version': version,
        'description': 'DeepSeek Search/Fetch CLI and MCP server',
        'homepage': root,
        'license': 'MIT|Apache-2.0',
        'architecture': {'64bit': {'url': f'{base}/{win}#/seekfetch.exe', 'hash': digest(win)}},
        'bin': 'seekfetch.exe',
    }
    for subdir, filename, content in [
        ('Formula', 'seekfetch.rb', formula),
        ('bucket', 'seekfetch.json', json.dumps(manifest, indent=2) + '\n'),
    ]:
        folder = output / subdir
        folder.mkdir(parents=True, exist_ok=True)
        (folder / filename).write_text(content, encoding='utf-8')


if __name__ == '__main__':
    tag, repo, dist, output = sys.argv[1:]
    generate(tag, repo, Path(dist), Path(output))
