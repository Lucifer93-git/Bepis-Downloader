use anyhow::{anyhow,bail,Context,Result};
use reqwest::blocking::Client;
use sha2::{Digest,Sha256};
use std::{io::{Read,Write},path::{Path,PathBuf},process::Command,time::Duration};
const REPO:&str="Lucifer93-git/Bepis-Downloader";
#[derive(Clone,Debug)]
pub struct Update{pub version:String,pub url:String,pub sha:String,pub size:u64}
fn client()->Result<Client>{Ok(Client::builder().https_only(true).redirect(reqwest::redirect::Policy::custom(|attempt|{let u=attempt.url();if attempt.previous().len()>=5||u.scheme()!="https"||!matches!(u.host_str(),Some("github.com"|"api.github.com"|"release-assets.githubusercontent.com"|"objects.githubusercontent.com")){attempt.error("Untrusted update redirect")}else{attempt.follow()}})).user_agent("BepisDB-Rust").timeout(Duration::from_secs(120)).build()?)}
pub fn check()->Result<Option<Update>>{
 let Some(current)=option_env!("BEPIS_RELEASE_TAG").and_then(release_key) else {return Ok(None);};
 let releases:Vec<serde_json::Value>=client()?.get(format!("https://api.github.com/repos/{REPO}/releases?per_page=100")).send()?.error_for_status()?.json()?;
 let mut updates=vec![];
 for r in releases{
  if r["draft"].as_bool()!=Some(false){continue;}
  let Some(tag)=r["tag_name"].as_str() else{continue;};
  let Some(key)=release_key(tag) else{continue;};
  if key<=current || (current.1.is_empty() && (!key.1.is_empty() || r["prerelease"].as_bool()==Some(true))){continue;}
  let expected=format!("BepisDB-{tag}-Windows.zip");
  if let Some(a)=r["assets"].as_array().and_then(|a|a.iter().find(|a|a["name"].as_str()==Some(expected.as_str()))){
   let url=a["browser_download_url"].as_str().unwrap_or_default();
   let sha=a["digest"].as_str().unwrap_or_default().strip_prefix("sha256:").unwrap_or("");
   if url==format!("https://github.com/{REPO}/releases/download/{tag}/{expected}")&&sha.len()==64&&sha.bytes().all(|b|b.is_ascii_hexdigit()){
    updates.push((key,Update{version:tag.into(),url:url.into(),sha:sha.to_lowercase(),size:a["size"].as_u64().unwrap_or(0)}));
   }
  }
 }
 Ok(updates.into_iter().max_by(|a,b|a.0.cmp(&b.0)).map(|(_,u)|u))
}
fn release_key(tag:&str)->Option<(u64,semver::Prerelease)>{
 let raw=tag.strip_prefix('r')?;
 let (number,suffix)=raw.split_once('-').unwrap_or((raw,""));
 let n=number.parse().ok()?;
 let pre=semver::Prerelease::new(suffix).ok()?;
 Some((n,pre))
}
pub fn prepare(update:&Update,mut progress:impl FnMut(u64,u64))->Result<PathBuf>{
 let work=tempfile::Builder::new().prefix("bepis-rust-update-").tempdir()?;
 let archive=work.path().join("update.zip");
 let mut response=client()?.get(&update.url).send()?.error_for_status()?;
 let mut f=std::fs::File::create(&archive)?;let mut hash=Sha256::new();let mut total=0u64;let mut buf=[0u8;65536];
 loop{let n=response.read(&mut buf)?;if n==0{break;}total+=n as u64;if total>512*1024*1024{bail!("Update exceeds size limit");}hash.update(&buf[..n]);f.write_all(&buf[..n])?;progress(total,update.size);}
 drop(f);
 if (update.size!=0&&total!=update.size)||format!("{:x}",hash.finalize())!=update.sha{bail!("Update checksum or size mismatch");}
 let payload=work.path().join("payload");std::fs::create_dir(&payload)?;
 let mut z=zip::ZipArchive::new(std::fs::File::open(&archive)?)?;
 for name in ["bepis-downloader.exe","selenium-manager.exe"]{
  let entry_name=if name=="selenium-manager.exe" && z.index_for_name("_internal/selenium-manager.exe").is_some(){"_internal/selenium-manager.exe"}else{name};
  let mut entry=z.by_name(entry_name).with_context(||format!("Missing {name}"))?;
  if entry.size()>256*1024*1024{bail!("Oversized update entry");}
  let mut out=std::fs::File::create(payload.join(name))?;let expected=entry.size();let copied=std::io::copy(&mut entry.take(256*1024*1024+1),&mut out)?;if copied!=expected||copied>256*1024*1024{bail!("Invalid update entry size");}
 }
 Ok(work.keep())
}
#[cfg(windows)]
pub fn launch(work:&Path)->Result<()>{
 let exe=std::env::current_exe()?;let dir=exe.parent().ok_or_else(||anyhow!("No install directory"))?;
 if exe.file_name().and_then(|s|s.to_str())!=Some("bepis-downloader.exe"){bail!("Rename the application to bepis-downloader.exe before updating");}
 let helper=work.join("apply-update.ps1");
 // Paths are separate arguments; the fixed script does not interpolate user input.
 std::fs::write(&helper,include_str!("apply-update.ps1"))?;
 Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-ExecutionPolicy","Bypass","-File"]).arg(&helper).arg(std::process::id().to_string()).arg(dir).arg(work).spawn()?;
 Ok(())
}
#[cfg(not(windows))]
pub fn launch(_: &Path)->Result<()>{bail!("Automatic installation is Windows-only")}
#[cfg(test)]
mod tests{use super::*;#[test]fn semantic_order(){assert!(release_key("r40-rc.10").unwrap()>release_key("r40-rc.3").unwrap());}}
