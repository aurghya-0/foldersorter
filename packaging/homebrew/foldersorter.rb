# Formula for FolderSorter (macOS and Linuxbrew), pinned to v0.1.3.
#
# For a new version update `url` and recompute the digest:
#   curl -L -s https://github.com/aurghya-0/foldersorter/archive/refs/tags/<tag>.tar.gz | shasum -a 256
#
# Local install:
#   brew install --formula ./packaging/homebrew/foldersorter.rb
#
# Tap install (put this file at Formula/foldersorter.rb in a repo named homebrew-tap):
#   brew tap aurghya-0/tap
#   brew install foldersorter

class Foldersorter < Formula
  desc "Organize folders by month/year and file type"
  homepage "https://github.com/aurghya-0/foldersorter"
  url "https://github.com/aurghya-0/foldersorter/archive/refs/tags/v0.1.3.tar.gz"
  sha256 "d3b3b3128b82159473e2dc31abd485c0b72e27057cd57a7ae688c3b405b4bb06"
  license "MIT"
  head "https://github.com/aurghya-0/foldersorter.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
    bin.install_symlink "foldersorter" => "fsrtr"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/foldersorter --version")
    assert_match version.to_s, shell_output("#{bin}/fsrtr --version")

    (testpath/"inbox").mkpath
    (testpath/"inbox/report.pdf").write("pdf")
    system bin/"fsrtr", "sort", testpath/"inbox"
    assert_path_exists testpath/"inbox"/Time.now.strftime("%Y-%m")/"Documents"/"report.pdf"
  end
end
