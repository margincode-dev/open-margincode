class Margincode < Formula
  desc "Context-first version control for coding agents (CLI, av alias and daemon)"
  homepage "https://github.com/margincode-dev/open-margincode"
  version "0.0.7"
  license "MIT"

  # Release assets as .github/workflows/release.yml names them. The tag is release/<version>.
  # No Intel macOS build is published.
  base = "https://github.com/margincode-dev/open-margincode/releases/download/release/#{version}"

  on_macos do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "c77ec3a77c1dd4ff414e9546030438020aa00a8fdf87f71fb5e1c0da170000da"
    end
  end

  on_linux do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "bc2a86128fa23d8a8e90bbb3692989b61bc068f9775c386b7b45f6ad3ffd6b1a"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "9a8e4a7dd9c0f41e12deac57264baca07008b07fdcde763b4ea3413ba57fec4f"
    end
  end

  def install
    bin.install "margincode", "av", "margincode-daemon"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/margincode --version")
  end
end
