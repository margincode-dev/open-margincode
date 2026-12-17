class Margincode < Formula
  desc "Context-first version control for coding agents (CLI, av alias and daemon)"
  homepage "https://github.com/margincode-dev/open-margincode"
  version "0.0.9"
  license "MIT"

  # Release assets as .github/workflows/release.yml names them. The tag is release/<version>.
  # No Intel macOS build is published.
  base = "https://github.com/margincode-dev/open-margincode/releases/download/release/#{version}"

  on_macos do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "be749ca5a9abfe658aa89710b8da02f9f278c81f7743e2a853a9e4ba6e4c331b"
    end
  end

  on_linux do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "db95afbd6d0324ac426a3a64b2f9276950672ce1658af634ac524df40edc8748"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "c724f73a8ad0738a36a3771b8afe4771d82b5ada87ef55b4e185f65102f09870"
    end
  end

  def install
    bin.install "margincode", "av", "margincode-daemon"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/margincode --version")
  end
end
