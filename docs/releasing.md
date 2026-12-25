# Phát hành lich

File này mô tả cách phát hành và những việc cần làm trước bản đầu tiên.

## Cách phát hành

1. Đặt `version` trong `Cargo.toml`, ví dụ `0.1.0`. Merge thay đổi này vào `main`.
2. Push tag khớp với version: `git tag v0.1.0 && git push origin v0.1.0`.
3. Tag chạy `.github/workflows/release.yml`. Target macOS Apple Silicon build trên runner tự quản (nhãn `macOS`) trên máy của người bảo trì, nên runner phải online. Các target khác dùng runner của GitHub. Workflow này:
   - Build `lich` cho 5 target: macOS (Apple Silicon, Intel), Linux (ARM64, x86_64, với musl nên một binary chạy trên mọi bản phân phối) và Windows (x86_64).
   - Tạo `THIRD-PARTY-LICENSES` bằng [cargo-about](https://github.com/EmbarkStudios/cargo-about) (`.github/build-setup.yml`). `about.toml` liệt kê các giấy phép được chấp nhận. Một dependency có giấy phép khác làm build thất bại, cho đến khi bạn xem xét nó.
   - Tạo một file nén cho mỗi target, có `LICENSE`, `NOTICE`, `README.md` và `THIRD-PARTY-LICENSES`.
   - Tạo GitHub Release với các file nén, `lich-installer.sh` (macOS, Linux) và `lich-installer.ps1` (Windows).
   - Push formula `lich.rb` vào `voquanghoa/homebrew-tap`, với secret `HOMEBREW_TAP_TOKEN`.

Pull request chỉ chạy bước `plan` (`pr-run-mode = "plan"`), nên cấu hình sai hiện ra trước khi merge. Để build thử mọi target trong một pull request, đặt tạm `pr-run-mode = "upload"`.

## release.yml

[dist](https://github.com/axodotdev/cargo-dist) tạo `release.yml` từ `dist-workspace.toml`. Đừng sửa file bằng tay: sửa cấu hình, rồi chạy `dist generate`. Có một ngoại lệ: trong job `publish-homebrew-formula`, tác giả các commit vào tap (`GITHUB_USER`, `GITHUB_EMAIL`) là người bảo trì, không phải bot của dist. `allow-dirty = ["ci"]` làm `dist generate` bỏ qua file này, nên hãy tạm xóa dòng đó, chạy `dist generate`, rồi đặt lại tác giả và dòng `allow-dirty`.

## crates.io

Chưa phát hành lên crates.io: tên crate `lich` đã có người khác dùng. Để phát hành sau, cần đổi tên package (binary vẫn là `lich`), rồi thêm một publish job như `.github/workflows/publish-crates.yml` của vtop2.

## Trước bản đầu tiên

- [ ] Repository là public. GitHub Release của repository private không tải được nếu không đăng nhập, nên Homebrew và các file cài đều thất bại.
- [ ] Secret `HOMEBREW_TAP_TOKEN` có trong repository: một token chỉ có quyền ghi vào `voquanghoa/homebrew-tap`.
- [ ] Lịch có sẵn trong `src/builtin_calendars.json` là các file ICS thật của dự án. Lịch "Thiên văn" vẫn là lịch Google dùng để test.
- [ ] Bản `0.1.0` chạy hết pipeline, và `brew install voquanghoa/tap/lich`, `lich-installer.sh`, `lich-installer.ps1` đều chạy được.

## Giấy phép

`lich` dùng giấy phép MIT. `NOTICE` ghi công vtop cho các theme. Các crate được build vào binary đều có giấy phép dễ dãi: MIT, Apache-2.0, Zlib, Unicode-3.0, và (từ phần TLS của `ureq`) ISC, BSD-3-Clause, CDLA-Permissive-2.0. MIT và Apache-2.0 yêu cầu kèm thông báo với binary, nên mỗi file nén có `THIRD-PARTY-LICENSES`.
