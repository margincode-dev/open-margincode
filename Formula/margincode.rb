class Margincode < Formula
  desc "Context-first version control for coding agents (CLI, av alias and daemon)"
  homepage "https://github.com/margincode-dev/open-margincode"
  version "0.0.18"
  license "MIT"

  # Release assets as .github/workflows/release.yml names them. The tag is release/<version>.
  base = "https://github.com/margincode-dev/open-margincode/releases/download/release/#{version}"

  on_macos do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "881f16a4b5df8209be75285e6987b39a94698b66e28526bdf613e7853c904fdd"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "454443b5c1c32eff1e808e314c91178ab4801165aa4a67cc76d842d41571b5f4"
    end
  end

  on_linux do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "d7c848af598c616782b2f13fe4c0658022cf570260fabbf638f9471ae9851552"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "0c9ac33c190f388d3236fb4cebf9bfe211f44ce3396ea801bed25d5e56f95a1a"
    end
  end

  def install
    bin.install "margincode", "av", "margincode-daemon"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/margincode --version")
  end
end
