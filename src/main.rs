#![cfg_attr(target_os="windows",windows_subsystem="windows")]
mod model;mod browser;mod engine;mod updater;mod cli;
use eframe::egui;
use model::*;
use engine::{Event,Progress};
use std::{path::PathBuf,sync::mpsc::{self,Receiver},time::Duration};
enum UpdateEvent{Checked(anyhow::Result<Option<updater::Update>>),Progress(u64,u64),Prepared(anyhow::Result<PathBuf>)}
struct App{
 settings:Settings, screen:usize, game:usize, mode:usize, ids:String,url:String,name:String,tags:String,author:String,gender:String,personality:String,pages:String,hidden:bool,types:[bool;3],
 base:String,folder:String,progress:Progress,logs:String,details:bool,receiver:Option<Receiver<Event>>,destination:Option<PathBuf>,message:String,banner:Option<egui::TextureHandle>,logo:Option<egui::TextureHandle>,update_rx:Option<Receiver<UpdateEvent>>,available_update:Option<updater::Update>,
}
fn texture(ctx:&egui::Context,name:&str,bytes:&[u8])->Option<egui::TextureHandle>{let img=image::load_from_memory(bytes).ok()?.to_rgba8();let size=[img.width() as usize,img.height() as usize];Some(ctx.load_texture(name,egui::ColorImage::from_rgba_unmultiplied(size,img.as_raw()),Default::default()))}
fn release_version()-> &'static str { option_env!("BEPIS_RELEASE_TAG").unwrap_or(env!("CARGO_PKG_VERSION")) }
fn rgb(r:u8,g:u8,b:u8)->egui::Color32{egui::Color32::from_rgb(r,g,b)}
fn panel(color:egui::Color32)->egui::Frame{egui::Frame::new().fill(rgb(16,27,46)).stroke(egui::Stroke::new(1.,color)).corner_radius(14.).inner_margin(22.)}
fn heading(ui:&mut egui::Ui,title:&str,subtitle:&str){ui.label(egui::RichText::new(title).size(30.).strong());ui.label(egui::RichText::new(subtitle).size(16.).color(rgb(158,176,208)));ui.add_space(18.);}
fn outlined(p:&egui::Painter,pos:egui::Pos2,text:&str,size:f32,color:egui::Color32){
 for (x,y) in [(-1.,-1.),(-1.,0.),(-1.,1.),(0.,-1.),(0.,1.),(1.,-1.),(1.,0.),(1.,1.)]{p.text(pos+egui::vec2(x,y),egui::Align2::LEFT_TOP,text,egui::FontId::proportional(size),egui::Color32::BLACK);}
 p.text(pos,egui::Align2::LEFT_TOP,text,egui::FontId::proportional(size),color);
}
fn browse(s:&mut String){if let Some(p)=rfd::FileDialog::new().pick_folder(){*s=p.display().to_string();}}
fn edit_menu(response:egui::Response,value:&mut String){
 response.context_menu(|ui|{
 if ui.button("Copy field").clicked(){ui.ctx().copy_text(value.clone());ui.close_menu();}
 if ui.button("Cut field").clicked(){ui.ctx().copy_text(std::mem::take(value));ui.close_menu();}
 if ui.button("Paste").clicked(){if let Ok(mut c)=arboard::Clipboard::new(){if let Ok(s)=c.get_text(){value.push_str(&s);}}ui.close_menu();}
 if ui.button("Clear field").clicked(){value.clear();ui.close_menu();}
 });
}
fn field(ui:&mut egui::Ui,label:&str,value:&mut String){ui.horizontal(|ui|{ui.add_sized([160.,26.],egui::Label::new(label));let r=ui.add_sized([ui.available_width().max(100.),26.],egui::TextEdit::singleline(value));edit_menu(r,value);});}
fn folder_field(ui:&mut egui::Ui,label:&str,value:&mut String){ui.horizontal(|ui|{ui.add_sized([160.,26.],egui::Label::new(label));let r=ui.add_sized([(ui.available_width()-85.).max(100.),26.],egui::TextEdit::singleline(value));edit_menu(r,value);if ui.button("Browse").clicked(){browse(value);}});}
fn open_path(p:&std::path::Path){#[cfg(target_os="windows")]let _=std::process::Command::new("explorer.exe").arg(p).spawn();#[cfg(not(target_os="windows"))]let _=std::process::Command::new("xdg-open").arg(p).spawn();}
impl App{
 fn new(cc:&eframe::CreationContext<'_>)->Self{
 #[cfg(windows)]
 {
 let root=std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(||PathBuf::from(r"C:\Windows"));
 if let Ok(bytes)=std::fs::read(root.join("Fonts").join("segoeui.ttf")){
 let mut fonts=egui::FontDefinitions::default();
 fonts.font_data.insert("Segoe UI".into(),egui::FontData::from_owned(bytes).into());
 fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0,"Segoe UI".into());
 cc.egui_ctx.set_fonts(fonts);
 }
 }
 let mut style=(*cc.egui_ctx.style()).clone();
 style.visuals=egui::Visuals::dark();
 style.visuals.panel_fill=rgb(8,17,31);
 style.visuals.window_fill=rgb(16,27,46);
 style.visuals.extreme_bg_color=rgb(7,16,29);
 style.visuals.override_text_color=Some(rgb(233,240,255));
 style.visuals.selection.bg_fill=rgb(47,140,255);
 style.visuals.widgets.inactive.bg_fill=rgb(27,42,66);
 style.visuals.widgets.hovered.bg_fill=rgb(38,58,91);
 style.visuals.widgets.active.bg_fill=rgb(47,140,255);
 style.spacing.item_spacing=egui::vec2(8.,10.);
 style.spacing.interact_size=egui::vec2(44.,32.);
 style.text_styles.insert(egui::TextStyle::Body,egui::FontId::proportional(15.));
 style.text_styles.insert(egui::TextStyle::Button,egui::FontId::proportional(15.));
 for w in [&mut style.visuals.widgets.inactive,&mut style.visuals.widgets.hovered,&mut style.visuals.widgets.active]{w.weak_bg_fill=w.bg_fill;w.corner_radius=egui::CornerRadius::same(8);}
 style.spacing.button_padding=egui::vec2(12.,8.);
 cc.egui_ctx.set_style(style);
 let settings=Settings::load();let base=Self::default_folder(&settings,0);
 Self{settings,screen:5,game:0,mode:0,ids:String::new(),url:String::new(),name:String::new(),tags:String::new(),author:String::new(),gender:String::new(),personality:String::new(),pages:"1".into(),hidden:false,types:[true;3],base,folder:String::new(),progress:Progress{phase:"Ready".into(),..Default::default()},logs:String::new(),details:false,receiver:None,destination:None,message:String::new(),banner:texture(&cc.egui_ctx,"banner",include_bytes!("../assets/banner.jpg")),logo:texture(&cc.egui_ctx,"logo",include_bytes!("../assets/app-icon.png")),update_rx:None,available_update:None}
 }
 fn default_folder(s:&Settings,g:usize)->String{let p=match g{0=>&s.kk_default_folder,1=>&s.ai_hs2_default_folder,_=>&s.default_save_location};if !p.is_empty(){p.clone()}else if !s.default_save_location.is_empty(){s.default_save_location.clone()}else{PathBuf::from(std::env::var_os("USERPROFILE").or_else(||std::env::var_os("HOME")).unwrap_or_default()).join("Downloads").display().to_string()}}
 fn select(&mut self,screen:usize){self.screen=screen;if screen<3{self.game=screen.min(2);self.base=Self::default_folder(&self.settings,self.game);self.url.clear();}}
 fn start(&mut self)->anyhow::Result<()>{
 if self.receiver.is_some(){anyhow::bail!("A download is already running");}
 if self.base.trim().is_empty(){anyhow::bail!("Choose a save location");}
 let route=if self.game==0{"koikatsu"}else{"aishoujo"};
 let source=if self.game<2&&self.mode<2{let r=if self.mode==0{route}else if self.game==0{"kkscenes"}else{"aiscenes"};Source::Ids(model::ids(&self.ids,r)?)}else{
 let user=self.game==2;let (start,end)=model::pages(&self.pages)?;
 if user&&!self.types.iter().any(|x|*x){anyhow::bail!("Select at least one download type");}
 let u=if self.url.trim().is_empty()&&!user{
 let mut u=url::Url::parse(&format!("{BASE}/{route}"))?;
 let mut seen=std::collections::HashSet::new();
 let tags=self.tags.split(',').map(str::trim).filter(|s|!s.is_empty()&&seen.insert(s.to_lowercase())).collect::<Vec<_>>().join(",");
 let gender=match self.gender.trim().to_lowercase().as_str(){""=>"","m"|"male"=>"Male","f"|"female"=>"Female",_=>anyhow::bail!("Gender must be Male, Female or blank")};
 for (k,v) in [("name",self.name.trim()),("tags",tags.as_str()),("gender",gender),("personality",self.personality.trim()),("author",if self.game==0{self.author.trim()}else{""})]{if !v.is_empty(){query(&mut u,k,Some(v));}}
 u
 }else{let u=validate_url(&self.url,route,user)?;self.settings.remember(user,u.as_str());self.settings.save()?;u};
 Source::Listing{url:u,user,hidden:self.hidden,start,end,types:if user{self.types}else{[true;3]}}
 };
 let mut dest=PathBuf::from(self.base.trim());
 let folder=self.folder.trim();
 if !folder.is_empty(){let p=std::path::Path::new(folder);if p.components().count()!=1||!matches!(p.components().next(),Some(std::path::Component::Normal(_))){anyhow::bail!("Folder name must be one folder, not a path");}
 if let Some(existing)=std::fs::read_dir(&dest).into_iter().flatten().filter_map(|e|e.ok()).find(|e|e.path().is_dir()&&e.file_name().to_string_lossy().eq_ignore_ascii_case(folder)){dest=existing.path();}else{dest.push(folder);}}
 let (tx,rx)=mpsc::channel();self.logs.clear();self.message.clear();self.progress=Progress{phase:"Preparing".into(),..Default::default()};self.destination=Some(dest.clone());self.receiver=Some(rx);
 engine::spawn(Job{source,destination:dest,settings:self.settings.clone()},tx);Ok(())
 }
 fn header(&self,ui:&mut egui::Ui){
 let (rect,_)=ui.allocate_exact_size(egui::vec2(ui.available_width(),126.),egui::Sense::hover());let p=ui.painter();p.rect_filled(rect,0.,egui::Color32::from_rgb(10,21,40));
 if let Some(tex)=&self.banner{let ratio=rect.width()/rect.height();let img=tex.aspect_ratio();let (u,v)=if ratio>img{(1.,img/ratio)}else{(ratio/img,1.)};let uv=egui::Rect::from_center_size(egui::pos2(0.5,0.5),egui::vec2(u,v));p.image(tex.id(),rect,uv,egui::Color32::WHITE);}
 let fade=(rect.width()*0.48).max(720.).min(rect.width());let mut mesh=egui::Mesh::default();let left=egui::Color32::from_rgba_unmultiplied(10,21,40,248);let right=egui::Color32::TRANSPARENT;
 mesh.colored_vertex(rect.left_top(),left);mesh.colored_vertex(egui::pos2(rect.left()+fade,rect.top()),right);mesh.colored_vertex(egui::pos2(rect.left()+fade,rect.bottom()),right);mesh.colored_vertex(rect.left_bottom(),left);mesh.add_triangle(0,1,2);mesh.add_triangle(0,2,3);p.add(egui::Shape::mesh(mesh));
 if let Some(tex)=&self.logo{let r=egui::Rect::from_min_size(rect.left_top()+egui::vec2(28.,31.),egui::vec2(54.,54.));p.image(tex.id(),r,egui::Rect::from_min_max(egui::Pos2::ZERO,egui::pos2(1.,1.)),egui::Color32::WHITE);}
 outlined(p,rect.left_top()+egui::vec2(110.,24.),"BepisDB Downloader",35.,rgb(233,240,255));
 outlined(p,rect.left_top()+egui::vec2(110.,78.),&format!("{}   •   Updated by LuC!f3r",release_version()),16.,rgb(157,184,255));
 }
 fn check_updates(&mut self){if self.update_rx.is_some()||self.receiver.is_some(){return;}let (tx,rx)=mpsc::channel();self.update_rx=Some(rx);std::thread::spawn(move||{let _=tx.send(UpdateEvent::Checked(updater::check()));});}
 fn install_update(&mut self){if self.update_rx.is_some()||self.receiver.is_some(){return;}let Some(update)=self.available_update.clone()else{return;};let (tx,rx)=mpsc::channel();self.update_rx=Some(rx);std::thread::spawn(move||{let result=updater::prepare(&update,|n,total|{let _=tx.send(UpdateEvent::Progress(n,total));});let _=tx.send(UpdateEvent::Prepared(result));});}

}
impl eframe::App for App{
 fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
 if ctx.input(|i|i.viewport().close_requested())&&self.receiver.is_some(){ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);self.message="Please wait for the active download to finish and clean up before closing.".into();}
 let mut finished=false;
 if let Some(rx)=&self.receiver{while let Ok(event)=rx.try_recv(){match event{Event::Log(s)=>{self.logs.push_str(&s);self.logs.push('\n');},Event::Progress(p)=>self.progress=p,Event::Finished(r)=>{finished=true;match r{Ok(p)=>self.progress=p,Err(e)=>{self.message=e.clone();self.logs.push_str(&e);self.progress.phase="Interrupted".into();}}}}}}
 if finished{self.receiver=None;}
 let mut update_done=false;
 if let Some(rx)=&self.update_rx{while let Ok(event)=rx.try_recv(){match event{
 UpdateEvent::Checked(r)=>{update_done=true;match r{Ok(Some(v))=>{self.message=format!("Update available: {}",v.version);self.available_update=Some(v);},Ok(None)=>{self.available_update=None;self.message="No newer Rust release available".into();},Err(e)=>self.message=format!("Update check failed: {e:#}")}},
 UpdateEvent::Progress(n,total)=>self.message=format!("Downloading update: {} / {} bytes",n,total),
 UpdateEvent::Prepared(r)=>{update_done=true;match r.and_then(|p|updater::launch(&p)){Ok(())=>ctx.send_viewport_cmd(egui::ViewportCommand::Close),Err(e)=>self.message=format!("Update failed: {e:#}")}}
 }}}
 if update_done{self.update_rx=None;}
 if self.receiver.is_some()||self.update_rx.is_some(){ctx.request_repaint_after(Duration::from_millis(100));}
 egui::TopBottomPanel::top("header").show(ctx,|ui|self.header(ui));
 egui::TopBottomPanel::bottom("status").exact_height(46.).frame(egui::Frame::new().fill(rgb(13,23,39)).inner_margin(12.)).show(ctx,|ui|{
 ui.horizontal(|ui|{ui.colored_label(rgb(143,182,255),format!("{}",self.progress.phase));ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(format!("Browser: {} ({})   |   Page delay: {}s   |   {}",self.settings.browser,self.settings.browser_mode,self.settings.website_load_interval,release_version()));});});
 });
 egui::SidePanel::left("navigation").resizable(false).exact_width(195.).frame(egui::Frame::new().fill(rgb(11,20,35)).inner_margin(16.)).show(ctx,|ui|{
 for (i,n) in [(5,"Home"),(0,"Koikatsu"),(1,"AI / HS2"),(2,"User Page"),(3,"Settings"),(4,"About"),(6,"Check for Updates")]{
 if ui.add_sized([ui.available_width(),46.],egui::Button::new(egui::RichText::new(n).size(16.)).fill(if self.screen==i{rgb(47,140,255)}else{rgb(11,20,35)}).stroke(egui::Stroke::NONE)).clicked(){if i==6{self.select(4);self.check_updates();}else{self.select(i);}}
 }
 });
 egui::CentralPanel::default().frame(egui::Frame::new().fill(rgb(8,17,31)).inner_margin(24.)).show(ctx,|ui|{egui::ScrollArea::vertical().show(ui,|ui|{
 if self.screen==5{
 heading(ui,"Select Download Mode","Choose how you want to download from BepisDB.");
 ui.columns(4,|cols|{for (i,(title,desc,color,target)) in [
 ("Koikatsu","Card IDs, scene IDs, URLs, tags, and search filters.",rgb(124,60,255),0),
 ("AI / HS2","AI Shoujo and Honey Select 2 cards, scenes, URLs, and searches.",rgb(47,140,255),1),
 ("User Page","Download directly from a BepisDB user profile, including hidden cards.",rgb(34,181,115),2),
 ("Updates","Check GitHub for a newer downloader version.",rgb(243,154,47),4)
 ].into_iter().enumerate(){panel(color).show(&mut cols[i],|ui|{let width=ui.available_width();ui.set_min_width(width);ui.set_min_height(220.);ui.with_layout(egui::Layout::top_down(egui::Align::LEFT),|ui|{ui.add_sized([width,32.],egui::Label::new(egui::RichText::new(title).size(22.).strong()));ui.allocate_ui_with_layout(egui::vec2(width,110.),egui::Layout::top_down(egui::Align::LEFT),|ui|{ui.add(egui::Label::new(egui::RichText::new(desc).color(rgb(158,176,208))).wrap());});});if ui.add_sized([width,42.],egui::Button::new("Open →").fill(color)).clicked(){self.select(target);if target==4{self.check_updates();}}});}});
 }else if self.screen==3{
 heading(ui,"Settings","Saved and reused on the next run.");
 panel(rgb(44,60,87)).show(ui,|ui|{
 ui.horizontal(|ui|{ui.add_sized([160.,26.],egui::Label::new("Browser"));egui::ComboBox::from_id_salt("browser").selected_text(&self.settings.browser).show_ui(ui,|ui|{for v in ["firefox","chrome","edge"]{ui.selectable_value(&mut self.settings.browser,v.into(),v);}});});
 ui.horizontal(|ui|{ui.add_sized([160.,26.],egui::Label::new("Browser mode"));egui::ComboBox::from_id_salt("browser_mode").selected_text(&self.settings.browser_mode).show_ui(ui,|ui|{for v in ["visible","headless"]{ui.selectable_value(&mut self.settings.browser_mode,v.into(),v);}});});
 ui.horizontal(|ui|{ui.add_sized([160.,26.],egui::Label::new("Page load delay (seconds)"));ui.add(egui::DragValue::new(&mut self.settings.website_load_interval).range(5..=300));});
 field(ui,"WebDriver executable (optional)",&mut self.settings.driver_path);
 ui.label("Automatic driver setup uses bundled Selenium Manager. Optional driver path overrides it.");
 if ui.button("Browse driver").clicked(){if let Some(p)=rfd::FileDialog::new().pick_file(){self.settings.driver_path=p.display().to_string();}}
 folder_field(ui,"Default save location",&mut self.settings.default_save_location);folder_field(ui,"Koikatsu default folder",&mut self.settings.kk_default_folder);folder_field(ui,"AI / HS2 default folder",&mut self.settings.ai_hs2_default_folder);
 ui.checkbox(&mut self.settings.notify_on_complete,"Windows notification when download finishes");ui.checkbox(&mut self.settings.close_browser_after_download,"Close browser after download");if ui.button("Save Settings").clicked(){self.message=match self.settings.save(){Ok(())=>"Settings saved".into(),Err(e)=>e.to_string()};}
 });
 }else if self.screen==4{
 heading(ui,"About",&format!("BepisDB Downloader {}",release_version()));ui.label(format!("Rust development build {}",release_version()));ui.label("Original project: BepisDB-downloader by 0AwsD0");ui.hyperlink("https://github.com/0AwsD0/BepisDB-downloader");ui.label("Updated by LuC!f3r");ui.hyperlink("https://github.com/Lucifer93-git/Bepis-Downloader/releases");if ui.button("Check for Updates").clicked(){self.check_updates();}
 if let Some(v)=&self.available_update{ui.label(format!("New version: {}",v.version));if ui.add_enabled(cfg!(windows)&&self.receiver.is_none()&&self.update_rx.is_none(),egui::Button::new("Update now")).clicked(){self.install_update();}}
 }else{
 heading(ui,["Koikatsu (KK)","AI Shoujo / Honey Select 2","User Page Download"][self.game],if self.game==2{"Directly downloads from the rendered user page without opening every card detail page."}else{"Direct IDs and listing/search downloads use the same safe completion and skip logic."});
 panel(rgb(44,60,87)).show(ui,|ui|{
 ui.add_enabled_ui(self.receiver.is_none()&&self.update_rx.is_none(),|ui|{
 if self.game<2{ui.horizontal(|ui|{for (i,n) in ["Card IDs","Scene IDs","URL / Search"].iter().enumerate(){ui.selectable_value(&mut self.mode,i,*n);}});}
 if self.game<2&&self.mode<2{field(ui,"IDs (123, 125-130)",&mut self.ids);}else{
 field(ui,if self.game==2{"User Page URL"}else{"BepisDB URL (optional)"},&mut self.url);
 let recent=if self.game==2{&self.settings.recent_user_urls}else{&self.settings.recent_search_urls};ui.horizontal(|ui|{ui.add_sized([160.,26.],egui::Label::new("Recent URLs"));egui::ComboBox::from_id_salt("recent_urls").selected_text("Select recent").show_ui(ui,|ui|{for s in recent{if ui.button(s).clicked(){self.url=s.clone();}}});});
 if self.game<2{field(ui,"Name",&mut self.name);field(ui,"Tags",&mut self.tags);if self.game==0{field(ui,"Card Author",&mut self.author);}field(ui,"Gender",&mut self.gender);field(ui,"Personality",&mut self.personality);}else{ui.horizontal(|ui|{ui.checkbox(&mut self.types[0],"Characters");ui.checkbox(&mut self.types[1],"Clothing (KK)");ui.checkbox(&mut self.types[2],"Scenes");});}
 ui.checkbox(&mut self.hidden,"Show hidden cards");field(ui,"Pages (1 onward or 2-4)",&mut self.pages);
 }
 folder_field(ui,"Save location",&mut self.base);field(ui,"Folder name",&mut self.folder);
 if ui.add_sized([180.,44.],egui::Button::new("Start Download").fill(if self.game==2{rgb(34,181,115)}else{rgb(47,140,255)})).clicked(){if let Err(e)=self.start(){self.message=format!("{e:#}");}}
 });
 });
 }
 if self.screen<3{ui.add_space(14.);panel(rgb(47,140,255)).show(ui,|ui|{ui.label(egui::RichText::new(format!("{}",self.progress.phase)).strong().color(if self.progress.phase=="Interrupted"||!self.progress.failed.is_empty(){rgb(255,179,107)}else{rgb(134,230,181)}));let p=&self.progress;
 ui.label(format!("Page: {} / {} | Processed: {} / {} | Downloaded: {} | Skipped: {} | Failed: {}",p.page,p.pages,p.done,p.total,p.downloaded,p.skipped,p.failed.len()));
 let ratio=if p.total>0{p.done as f32/p.total as f32}else if p.phase=="Complete"{1.}else{0.};ui.add(egui::ProgressBar::new(ratio.clamp(0.,1.)).show_percentage());
 ui.horizontal(|ui|{
 if ui.add_enabled(self.destination.as_ref().is_some_and(|p|p.is_dir()),egui::Button::new("Open Download Folder")).clicked(){if let Some(p)=&self.destination{open_path(p);}}
 if ui.add_enabled(!self.progress.failed.is_empty(),egui::Button::new("Copy Failed IDs")).clicked(){match arboard::Clipboard::new().and_then(|mut c|c.set_text(self.progress.failed.join(", "))){Ok(())=>self.message="Copied failed IDs".into(),Err(e)=>self.message=e.to_string()}}
 if ui.add_enabled(!self.progress.failed.is_empty(),egui::Button::new("Export Failed IDs")).clicked(){if let Some(p)=rfd::FileDialog::new().set_file_name("bepis-failed-ids.txt").save_file(){self.message=match std::fs::write(p,self.progress.failed.join("\n")){Ok(())=>"Exported failed IDs".into(),Err(e)=>e.to_string()};}}
 });
 });}
 if self.screen<3||self.screen==5{ui.add_space(12.);panel(rgb(44,60,87)).show(ui,|ui|{
 ui.horizontal(|ui|{if ui.button(if self.details{"Hide Details"}else{"Show Details"}).clicked(){self.details=!self.details;}ui.label("Raw downloader output");});
 if self.details{egui::ScrollArea::vertical().id_salt("raw").max_height(220.).stick_to_bottom(true).show(ui,|ui|{ui.add(egui::TextEdit::multiline(&mut self.logs.as_str()).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).interactive(false));});}
 });}
 if !self.message.is_empty()&&(self.screen>=3||self.progress.phase!="Interrupted"){ui.separator();ui.label(&self.message);}
 });});
 }
}
fn main()->eframe::Result<()> {if std::env::args_os().len()>1{if let Err(e)=cli::run(){eprintln!("{e:#}");std::process::exit(1);}return Ok(());}let icon=eframe::icon_data::from_png_bytes(include_bytes!("../assets/app-icon.png")).ok();let options=eframe::NativeOptions{viewport:{let v=egui::ViewportBuilder::default();if let Some(icon)=icon{v.with_icon(icon)}else{v}}.with_inner_size([1380.,860.]).with_min_inner_size([1120.,720.]),..Default::default()};eframe::run_native(&format!("BepisDB Downloader {} - LuC!f3r",release_version()),options,Box::new(|cc|Ok(Box::new(App::new(cc)))))}
