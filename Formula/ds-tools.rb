class DsTools < Formula
  desc "DeepSeek ASR, OCR, Fetch, Search and TTS CLI"
  homepage "https://github.com/NoRegret-L/ds-tools"
  version "0.7.0"
  license any_of: ["MIT", "Apache-2.0"]
  depends_on :macos

  on_arm do
    url "https://github.com/NoRegret-L/ds-tools/releases/download/v0.7.0/ds-tools-v0.7.0-macos-aarch64.tar.gz"
    sha256 "724746db8287c892c2cc2c40b59343f2feb13cc20498274f7d82c5d9417a8fd3"
  end
  on_intel do
    url "https://github.com/NoRegret-L/ds-tools/releases/download/v0.7.0/ds-tools-v0.7.0-macos-x86_64.tar.gz"
    sha256 "692377a7d08f871e311943d1ed395929350f4e8705bc73ee55494b956ec826de"
  end

  def install
    bin.install "ds"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/ds --version")
  end
end
