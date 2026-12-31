class Margincode < Formula
  desc "Context-first version control for coding agents (CLI, av alias and daemon)"
  homepage "https://github.com/margincode-dev/open-margincode"
  version "0.0.20"
  license "MIT"

  # Release assets as .github/workflows/release.yml names them. The tag is release/<version>.
  base = "https://github.com/margincode-dev/open-margincode/releases/download/release/#{version}"

  on_macos do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "88ab49125bd8a93e8dd5b11cf60a6ca26709fdd994ebba6815d3ed6a93fab691"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "de990f57241477ee071d4292f184b1dbb254a5a512b22ca13d7513f51643dd0e"
    end
  end

  on_linux do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "1f435edb92c7023af39e452bc5e18afcbc5864c3f2175758f7be6d6336a3ee0d"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "7d0db9ed60629283a41b9e8a6c4bb20fcc443b8b34ab4e5d13c2ca2462098899"
    end
  end

  def install
    bin.install "margincode", "av", "margincode-daemon"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/margincode --version")
  end
end
