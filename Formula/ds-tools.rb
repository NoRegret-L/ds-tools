class DsTools < Formula
  desc "DeepSeek ASR, OCR, Fetch, Search and TTS CLI"
  homepage "https://github.com/NoRegret-L/ds-tools"
  version "0.11.0"
  license any_of: ["MIT", "Apache-2.0"]
  depends_on :macos

  on_arm do
    url "https://github.com/NoRegret-L/ds-tools/releases/download/v0.11.0/ds-tools-v0.11.0-macos-aarch64.tar.gz"
    sha256 "35a8b17a96c988f01553b2e2c0f466fa46303543e26725c4598df138ca83bd54"
  end
  on_intel do
    url "https://github.com/NoRegret-L/ds-tools/releases/download/v0.11.0/ds-tools-v0.11.0-macos-x86_64.tar.gz"
    sha256 "835832348a8a3723d39c7dfa16afaadd3dd3491237bb52ee5b136e6d7ade0f00"
  end

  def install
    bin.install "ds"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/ds --version")
  end
end
