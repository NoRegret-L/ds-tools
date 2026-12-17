class DsTools < Formula
  desc "DeepSeek ASR, OCR, Fetch, Search and TTS CLI"
  homepage "https://github.com/NoRegret-L/ds-tools"
  version "0.10.0"
  license any_of: ["MIT", "Apache-2.0"]
  depends_on :macos

  on_arm do
    url "https://github.com/NoRegret-L/ds-tools/releases/download/v0.10.0/ds-tools-v0.10.0-macos-aarch64.tar.gz"
    sha256 "112cdbf8601a888def349de051c5c294a0e997907d20847973f52d091b8ac46e"
  end
  on_intel do
    url "https://github.com/NoRegret-L/ds-tools/releases/download/v0.10.0/ds-tools-v0.10.0-macos-x86_64.tar.gz"
    sha256 "cd44ad6d49ed7f5c833b3063abfa50132ef57ba10b570b1eb61bda4ff3acd5bd"
  end

  def install
    bin.install "ds"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/ds --version")
  end
end
