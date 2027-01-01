class Margincode < Formula
  desc "One memory for all your coding agents, pinned to the code"
  homepage "https://github.com/margincode-dev/open-margincode"
  version "0.0.21"
  license "MIT"

  # Release assets as .github/workflows/release.yml names them. The tag is release/<version>.
  base = "https://github.com/margincode-dev/open-margincode/releases/download/release/#{version}"

  on_macos do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "ef7b70a866d218ad1b514dcd12c063fe35f29e4945a8430ff7fe76f7bbaa086e"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "a39ce58874b08821ac53871f7ba17beb7588dec023a7773b1590405ff3364be3"
    end
  end

  on_linux do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "329401ae9a883d5ed2923bf855da4c63e4aea1805a4accb68c51e3db9501938e"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "b9b290ff034e41a50601723bb47d49cd697b251eaeb28ef748089daae41559b8"
    end
  end

  def install
    bin.install "margincode", "av", "margincode-daemon"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/margincode --version")
  end
end
