class Margincode < Formula
  desc "Context-first version control for coding agents (CLI, av alias and daemon)"
  homepage "https://github.com/margincode-dev/open-margincode"
  version "0.0.19"
  license "MIT"

  # Release assets as .github/workflows/release.yml names them. The tag is release/<version>.
  base = "https://github.com/margincode-dev/open-margincode/releases/download/release/#{version}"

  on_macos do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "5a5ba99ba5620731a558618384141f9415dc1126dd87ceeae919e6bf165802ba"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "700623f0910fcccadb5d44137e55a0fc5ffd98cafcd3cea2dfc475d64156ac17"
    end
  end

  on_linux do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "bc0f129f144be8e96287b266c1c5764c328e78cf32811e19dc66316e964ee5c0"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "387102891bfd539d6fed9f2912e3c125d40178d6fdba687b8b989238472570b1"
    end
  end

  def install
    bin.install "margincode", "av", "margincode-daemon"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/margincode --version")
  end
end
