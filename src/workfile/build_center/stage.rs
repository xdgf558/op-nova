use super::*;

// An owned, unique directory. Never clean up a replacement at the same path.
pub(super) struct Folder {
    pub path: PathBuf,
    id: String,
    owned: bool,
}
impl Folder {
    pub fn create(path: PathBuf) -> Result<Self> {
        let mut options = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            options.mode(0o700);
        }
        options.create(&path)?;
        Ok(Self { id: directory_id(&path)?, path, owned: true })
    }
    pub fn check(&self) -> Result<()> {
        ensure!(directory_id(&self.path)? == self.id && canonical(&self.path)? == self.path, changed());
        Ok(())
    }
    pub fn publish(mut self, dest: &Path) -> Result<()> {
        self.check()?;
        transfer::publish_new(&self.path, dest)?;
        self.owned = false;
        Ok(())
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        if self.owned && self.check().is_ok() {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

pub(super) struct Stage {
    pub lib: Library,
    folder: Folder,
}
impl Stage {
    pub fn copy(src: &Library, report: &Preflight) -> Result<Self> {
        src.verify_opened()?;
        let parent = canonical(&std::env::temp_dir())?;
        ensure!(!parent.starts_with(&src.0), "Choose a build scratch directory outside the project");
        let folder = Folder::create(parent.join(format!("op-nova-export-{}", library::stamp())))?;
        let lib = Library::at(folder.path.clone());
        for name in report.files.keys() {
            let input = src.0.join(name);
            ensure!(
                input.symlink_metadata()?.is_file() && canonical(&input)?.starts_with(&src.0),
                changed()
            );
            let dest = lib.0.join(name);
            fs::create_dir_all(dest.parent().context("Invalid source path")?)?;
            let mut file = fs::File::create_new(dest)?;
            io::copy(&mut fs::File::open(input)?, &mut file)?;
        }
        let output = Self { lib: pin(&lib, Some(&report.project_id))?, folder };
        output.check(report)?;
        src.verify_opened()?;
        Ok(output)
    }
    pub fn check(&self, report: &Preflight) -> Result<()> {
        self.folder.check()?;
        self.lib.verify_opened()?;
        ensure!(transfer::project_sources(&self.lib, false)? == report.files, changed());
        Ok(())
    }
}
