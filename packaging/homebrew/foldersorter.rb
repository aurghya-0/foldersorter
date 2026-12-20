# Template Homebrew formula for FolderSorter (macOS and Linuxbrew).
#
# Before installing:
#   1. Tag a release (for example v0.1.0) with the source archive.
#   2. Replace SHA256 with the tarball digest:
#        curl -L -s https://github.com/aurghya-0/foldersorter/archive/refs/tags/v0.1.0.tar.gz | shasum -a 256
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
  url "https://github.com/aurghya-0/foldersorter/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "SHA256"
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
