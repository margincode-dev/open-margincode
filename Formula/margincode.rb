class Margincode < Formula
  desc "Context-first version control for coding agents (CLI, av alias and daemon)"
  homepage "https://github.com/margincode-dev/open-margincode"
  version "0.0.13"
  license "MIT"

  # Release assets as .github/workflows/release.yml names them. The tag is release/<version>.
  base = "https://github.com/margincode-dev/open-margincode/releases/download/release/#{version}"

  on_macos do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "f93cb40711bb1a8fdac26bd890a9a418171e18878f14ef7e40e0c0451fc328b2"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "2f09f28bb4a9c810bf462c08abf992d2b030ba6883a0461c5a19a5db28f30006"
    end
  end

  on_linux do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "53e6ddb0c73b2421cde785923a4ff4e4d1a90463eba38be5adc4fb02ffae3c3d"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "f1eaece0a55c60456daab89f569f8600964df81a0ddfe8a8e0b4d7f932960d99"
    end
  end

  def install
    bin.install "margincode", "av", "margincode-daemon"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/margincode --version")
  end
end
