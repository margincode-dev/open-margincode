class Margincode < Formula
  desc "Context-first version control for coding agents (CLI, av alias and daemon)"
  homepage "https://github.com/margincode-dev/open-margincode"
  version "0.0.6"
  license "MIT"

  # Release assets as .github/workflows/release.yml names them. The tag is release/<version>.
  # No Intel macOS build is published.
  base = "https://github.com/margincode-dev/open-margincode/releases/download/release/#{version}"

  on_macos do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "3efe2fdc67b3e46a40b8260a7bd687c47e1d219c7d01a5077f1004d4f409f0e5"
    end
  end

  on_linux do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "a1cfd35a479128408993959092d0017c52a828175a76560745d48c5fc867caa3"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "c10883f95049f8247871b8eadcbe9029036fcd4c87214f437a4dc200559abb81"
    end
  end

  def install
    bin.install "margincode", "av", "margincode-daemon"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/margincode --version")
  end
end
