class Margincode < Formula
  desc "Context-first version control for coding agents (CLI, av alias and daemon)"
  homepage "https://github.com/margincode-dev/open-margincode"
  version "0.0.12"
  license "MIT"

  # Release assets as .github/workflows/release.yml names them. The tag is release/<version>.
  # Intel macOS builds start with the release after 0.0.12: add its on_intel block then.
  base = "https://github.com/margincode-dev/open-margincode/releases/download/release/#{version}"

  on_macos do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "c37eca1c8cc79926aefea86882d911332b64a64320f8ff615c7e54519037f96a"
    end
  end

  on_linux do
    on_arm do
      url "#{base}/margincode-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "ddebb70b4b5a655ec4f4abac00f703025a448441b65360d5c5c37a1f51883668"
    end
    on_intel do
      url "#{base}/margincode-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "a4c8d57aea7be61742048847e7932864eacafd202226bb62bb8b87cecf1fc76e"
    end
  end

  def install
    bin.install "margincode", "av", "margincode-daemon"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/margincode --version")
  end
end
