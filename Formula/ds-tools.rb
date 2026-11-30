class DsTools < Formula
  desc "DeepSeek ASR, OCR, Fetch, Search and TTS CLI"
  homepage "https://github.com/NoRegret-L/ds-tools"
  version "0.8.0"
  license any_of: ["MIT", "Apache-2.0"]
  depends_on :macos

  on_arm do
    url "https://github.com/NoRegret-L/ds-tools/releases/download/v0.8.0/ds-tools-v0.8.0-macos-aarch64.tar.gz"
    sha256 "7f9e647cab822e3f0e7043f88c5f1b528a8c5609f83d46003e0923284808861c"
  end
  on_intel do
    url "https://github.com/NoRegret-L/ds-tools/releases/download/v0.8.0/ds-tools-v0.8.0-macos-x86_64.tar.gz"
    sha256 "d903708c7b5b2220e798d1ffeee08783b4951cb591eb0faf894ca3e20a947437"
  end

  def install
    bin.install "ds"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/ds --version")
  end
end
