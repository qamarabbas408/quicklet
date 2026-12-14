pub(crate) const MAX_INPUT_FILES: usize = 8;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ActionInfo {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) description: String,
    pub(crate) enabled: bool,
    pub(crate) input: Option<String>,
}

pub(crate) fn accepts_folders(action_id: &str) -> bool {
    action_id == "archive.create_zip"
}

pub(crate) fn max_files_for_action(action_id: &str) -> usize {
    if action_id == "archive.create_zip" {
        return 500;
    }
    if matches!(
        action_id,
        "images.convert_format"
            | "images.compress"
            | "images.resize"
            | "pdf.split"
            | "pdf.compress"
            | "pdf.extract_pages"
            | "pdf.delete_pages"
            | "pdf.rotate_pages"
    ) {
        1
    } else {
        MAX_INPUT_FILES
    }
}

pub(crate) fn action_input_kind(action_id: &str) -> Option<&'static str> {
    match action_id {
        "images.convert_to_pdf" => Some("images"),
        "images.convert_format" | "images.compress" | "images.resize" => Some("image"),
        "pdf.merge" | "pdf.split" | "pdf.compress" | "pdf.extract_pages" | "pdf.delete_pages"
        | "pdf.rotate_pages" => Some("pdf"),
        _ => None,
    }
}

pub(crate) fn filter_for_action(action_id: &str) -> Option<(&'static str, &'static [&'static str])> {
    match action_input_kind(action_id) {
        Some("images") => Some((
            "Images",
            &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"],
        )),
        Some("image") => Some(("Images", &["png", "jpg", "jpeg", "webp"])),
        Some("pdf") => Some(("PDF documents", &["pdf"])),
        Some("documents") => Some((
            "Documents",
            &["pdf", "doc", "docx", "txt", "md", "markdown", "rtf", "odt"],
        )),
        _ => None,
    }
}

pub(crate) fn category_actions(category_id: &str) -> Vec<ActionInfo> {
    let action =
        |id: &str, label: &str, description: &str, enabled: bool, input: Option<&str>| ActionInfo {
            id: id.to_string(),
            label: label.to_string(),
            description: description.to_string(),
            enabled,
            input: input.map(str::to_string),
        };

    match category_id {
        "images" => vec![
            action(
                "images.convert_to_pdf",
                "Convert to PDF",
                "Turn images into a PDF document",
                true,
                Some("images"),
            ),
            action(
                "images.convert_format",
                "Convert Image",
                "Convert between PNG, JPEG, and WebP",
                true,
                Some("image"),
            ),
            action(
                "images.compress",
                "Compress Image",
                "Reduce file size without changing format or dimensions",
                true,
                Some("image"),
            ),
            action(
                "images.resize",
                "Resize Image",
                "Change image dimensions with fit, crop, or stretch",
                true,
                Some("image"),
            ),
        ],
        "pdf" => vec![
            action(
                "pdf.merge",
                "Merge PDFs",
                "Combine PDF files into one document",
                true,
                Some("pdf"),
            ),
            action(
                "pdf.split",
                "Split PDF",
                "Split into separate PDFs or custom ranges",
                true,
                Some("pdf"),
            ),
            action(
                "pdf.compress",
                "Compress PDF",
                "Reduce PDF file size with lossless or image recompression",
                true,
                Some("pdf"),
            ),
            action(
                "pdf.extract_pages",
                "Extract Pages",
                "Keep only selected pages in a new PDF",
                true,
                Some("pdf"),
            ),
            action(
                "pdf.delete_pages",
                "Delete Pages",
                "Remove selected pages from a copy",
                true,
                Some("pdf"),
            ),
            action(
                "pdf.rotate_pages",
                "Rotate Pages",
                "Preview and rotate selected pages",
                true,
                Some("pdf"),
            ),
        ],
        "compress" => vec![
            action(
                "archive.create_zip",
                "Create ZIP",
                "Create a ZIP archive from files and folders",
                true,
                None,
            ),
            action(
                "archive.extract",
                "Extract Archive",
                "Unpack an archive",
                false,
                None,
            ),
        ],
        "documents" => vec![
            action(
                "documents.convert",
                "Convert format",
                "Convert document formats",
                false,
                None,
            ),
            action(
                "documents.extract_text",
                "Extract text",
                "Save text from a document",
                false,
                None,
            ),
        ],
        "tools" => vec![action(
            "tools.utilities",
            "Quick utilities",
            "More tools coming soon",
            false,
            None,
        )],
        "settings" => vec![
            action(
                "settings.about",
                "About Quicklet",
                "Version and product information",
                true,
                None,
            ),
            action(
                "settings.preferences",
                "Preferences",
                "Appearance and behavior",
                false,
                None,
            ),
            action(
                "settings.shortcuts",
                "Shortcuts",
                "Change the global shortcut",
                false,
                None,
            ),
        ],
        _ => Vec::new(),
    }
}

pub(crate) fn all_actions() -> Vec<ActionInfo> {
    [
        "images",
        "pdf",
        "compress",
        "documents",
        "tools",
        "settings",
    ]
    .into_iter()
    .flat_map(category_actions)
    .collect()
}

pub(crate) fn find_action(action_id: &str) -> Option<ActionInfo> {
    all_actions()
        .into_iter()
        .find(|action| action.id == action_id)
}

pub(crate) fn extension_is_allowed(action_id: &str, extension: Option<&str>) -> bool {
    match filter_for_action(action_id) {
        Some((_, allowed)) => extension.is_some_and(|extension| allowed.contains(&extension)),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn applies_category_filters_only_where_defined() {
        let (images_name, images_extensions) =
            super::filter_for_action("images.convert_to_pdf").expect("images should have filters");
        assert_eq!(images_name, "Images");
        assert!(images_extensions.contains(&"png"));
        assert!(images_extensions.contains(&"webp"));

        let (pdf_name, pdf_extensions) =
            super::filter_for_action("pdf.merge").expect("PDF merge should have filters");
        assert_eq!(pdf_name, "PDF documents");
        assert_eq!(pdf_extensions, &["pdf"]);

        let (split_name, split_extensions) =
            super::filter_for_action("pdf.split").expect("PDF split should have filters");
        assert_eq!(split_name, "PDF documents");
        assert_eq!(split_extensions, &["pdf"]);

        let (compress_name, compress_extensions) =
            super::filter_for_action("pdf.compress").expect("PDF compress should have filters");
        assert_eq!(compress_name, "PDF documents");
        assert_eq!(compress_extensions, &["pdf"]);

        for action in ["pdf.extract_pages", "pdf.delete_pages", "pdf.rotate_pages"] {
            let (name, extensions) = super::filter_for_action(action).expect("PDF page action");
            assert_eq!(name, "PDF documents");
            assert_eq!(extensions, &["pdf"]);
        }

        assert!(super::filter_for_action("compress.files").is_none());
        assert!(super::filter_for_action("settings.preferences").is_none());
    }

    #[test]
    fn enforces_extension_filters_for_actions() {
        assert!(super::extension_is_allowed(
            "images.convert_to_pdf",
            Some("png")
        ));
        assert!(!super::extension_is_allowed(
            "images.convert_to_pdf",
            Some("pdf")
        ));
        assert!(!super::extension_is_allowed("images.convert_to_pdf", None));
        assert!(super::filter_for_action("compress.files").is_none());
    }

    #[test]
    fn action_catalog_exposes_enabled_image_actions() {
        let actions = super::category_actions("images");
        let enabled: Vec<_> = actions
            .iter()
            .filter(|action| action.enabled)
            .map(|action| action.id.as_str())
            .collect();

        assert_eq!(
            enabled,
            [
                "images.convert_to_pdf",
                "images.convert_format",
                "images.compress",
                "images.resize"
            ]
        );
        assert!(actions.iter().all(|action| action.enabled));
        for id in ["images.convert_format", "images.compress", "images.resize"] {
            assert_eq!(super::max_files_for_action(id), 1);
            assert_eq!(
                super::filter_for_action(id),
                Some(("Images", &["png", "jpg", "jpeg", "webp"][..]))
            );
        }

        let pdf_actions = super::category_actions("pdf");
        assert!(
            pdf_actions
                .iter()
                .any(|action| action.id == "pdf.merge" && action.enabled)
        );
        assert!(
            pdf_actions
                .iter()
                .any(|action| action.id == "pdf.split" && action.enabled)
        );
        assert!(
            pdf_actions
                .iter()
                .any(|action| action.id == "pdf.compress" && action.enabled)
        );
        for id in ["pdf.extract_pages", "pdf.delete_pages", "pdf.rotate_pages"] {
            assert!(
                pdf_actions
                    .iter()
                    .any(|action| action.id == id && action.enabled)
            );
        }

        let settings_actions = super::category_actions("settings");
        assert!(
            settings_actions
                .iter()
                .any(|action| action.id == "settings.about" && action.enabled)
        );
        assert!(
            settings_actions
                .iter()
                .any(|action| action.id == "settings.preferences" && !action.enabled)
        );
    }

    #[test]
    fn action_behavior_is_characterized() {
        struct ExpectedAction {
            id: &'static str,
            label: &'static str,
            description: &'static str,
            enabled: bool,
            max_files: usize,
            input_kind: Option<&'static str>,
            filter: Option<(&'static str, &'static [&'static str])>,
            accepts_folders: bool,
        }

        const EXTENSIONS: [Option<&str>; 15] = [
            None,
            Some("png"),
            Some("jpg"),
            Some("jpeg"),
            Some("webp"),
            Some("gif"),
            Some("bmp"),
            Some("tif"),
            Some("tiff"),
            Some("pdf"),
            Some("doc"),
            Some("txt"),
            Some("md"),
            Some("zip"),
            Some("xyz"),
        ];

        let expected = [
            ExpectedAction {
                id: "images.convert_to_pdf",
                label: "Convert to PDF",
                description: "Turn images into a PDF document",
                enabled: true,
                max_files: 8,
                input_kind: Some("images"),
                filter: Some((
                    "Images",
                    &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"],
                )),
                accepts_folders: false,
            },
            ExpectedAction {
                id: "images.convert_format",
                label: "Convert Image",
                description: "Convert between PNG, JPEG, and WebP",
                enabled: true,
                max_files: 1,
                input_kind: Some("image"),
                filter: Some(("Images", &["png", "jpg", "jpeg", "webp"])),
                accepts_folders: false,
            },
            ExpectedAction {
                id: "images.compress",
                label: "Compress Image",
                description: "Reduce file size without changing format or dimensions",
                enabled: true,
                max_files: 1,
                input_kind: Some("image"),
                filter: Some(("Images", &["png", "jpg", "jpeg", "webp"])),
                accepts_folders: false,
            },
            ExpectedAction {
                id: "images.resize",
                label: "Resize Image",
                description: "Change image dimensions with fit, crop, or stretch",
                enabled: true,
                max_files: 1,
                input_kind: Some("image"),
                filter: Some(("Images", &["png", "jpg", "jpeg", "webp"])),
                accepts_folders: false,
            },
            ExpectedAction {
                id: "pdf.merge",
                label: "Merge PDFs",
                description: "Combine PDF files into one document",
                enabled: true,
                max_files: 8,
                input_kind: Some("pdf"),
                filter: Some(("PDF documents", &["pdf"])),
                accepts_folders: false,
            },
            ExpectedAction {
                id: "pdf.split",
                label: "Split PDF",
                description: "Split into separate PDFs or custom ranges",
                enabled: true,
                max_files: 1,
                input_kind: Some("pdf"),
                filter: Some(("PDF documents", &["pdf"])),
                accepts_folders: false,
            },
            ExpectedAction {
                id: "pdf.compress",
                label: "Compress PDF",
                description: "Reduce PDF file size with lossless or image recompression",
                enabled: true,
                max_files: 1,
                input_kind: Some("pdf"),
                filter: Some(("PDF documents", &["pdf"])),
                accepts_folders: false,
            },
            ExpectedAction {
                id: "pdf.extract_pages",
                label: "Extract Pages",
                description: "Keep only selected pages in a new PDF",
                enabled: true,
                max_files: 1,
                input_kind: Some("pdf"),
                filter: Some(("PDF documents", &["pdf"])),
                accepts_folders: false,
            },
            ExpectedAction {
                id: "pdf.delete_pages",
                label: "Delete Pages",
                description: "Remove selected pages from a copy",
                enabled: true,
                max_files: 1,
                input_kind: Some("pdf"),
                filter: Some(("PDF documents", &["pdf"])),
                accepts_folders: false,
            },
            ExpectedAction {
                id: "pdf.rotate_pages",
                label: "Rotate Pages",
                description: "Preview and rotate selected pages",
                enabled: true,
                max_files: 1,
                input_kind: Some("pdf"),
                filter: Some(("PDF documents", &["pdf"])),
                accepts_folders: false,
            },
            ExpectedAction {
                id: "archive.create_zip",
                label: "Create ZIP",
                description: "Create a ZIP archive from files and folders",
                enabled: true,
                max_files: 500,
                input_kind: None,
                filter: None,
                accepts_folders: true,
            },
            ExpectedAction {
                id: "archive.extract",
                label: "Extract Archive",
                description: "Unpack an archive",
                enabled: false,
                max_files: 8,
                input_kind: None,
                filter: None,
                accepts_folders: false,
            },
            ExpectedAction {
                id: "documents.convert",
                label: "Convert format",
                description: "Convert document formats",
                enabled: false,
                max_files: 8,
                input_kind: None,
                filter: None,
                accepts_folders: false,
            },
            ExpectedAction {
                id: "documents.extract_text",
                label: "Extract text",
                description: "Save text from a document",
                enabled: false,
                max_files: 8,
                input_kind: None,
                filter: None,
                accepts_folders: false,
            },
            ExpectedAction {
                id: "tools.utilities",
                label: "Quick utilities",
                description: "More tools coming soon",
                enabled: false,
                max_files: 8,
                input_kind: None,
                filter: None,
                accepts_folders: false,
            },
            ExpectedAction {
                id: "settings.about",
                label: "About Quicklet",
                description: "Version and product information",
                enabled: true,
                max_files: 8,
                input_kind: None,
                filter: None,
                accepts_folders: false,
            },
            ExpectedAction {
                id: "settings.preferences",
                label: "Preferences",
                description: "Appearance and behavior",
                enabled: false,
                max_files: 8,
                input_kind: None,
                filter: None,
                accepts_folders: false,
            },
            ExpectedAction {
                id: "settings.shortcuts",
                label: "Shortcuts",
                description: "Change the global shortcut",
                enabled: false,
                max_files: 8,
                input_kind: None,
                filter: None,
                accepts_folders: false,
            },
        ];

        let actions = super::all_actions();
        assert_eq!(actions.len(), expected.len());

        for (action, expected) in actions.iter().zip(expected) {
            assert_eq!(action.id, expected.id);
            assert_eq!(action.label, expected.label);
            assert_eq!(action.description, expected.description);
            assert_eq!(action.enabled, expected.enabled);
            assert_eq!(super::max_files_for_action(&action.id), expected.max_files);
            assert_eq!(super::action_input_kind(&action.id), expected.input_kind);
            assert_eq!(
                super::filter_for_action(&action.id),
                expected.filter,
                "filter for {}",
                action.id
            );
            assert_eq!(
                super::accepts_folders(&action.id),
                expected.accepts_folders,
                "accepts folders for {}",
                action.id
            );

            for extension in EXTENSIONS {
                let allowed = match expected.filter {
                    Some((_, extensions)) => {
                        extension.is_some_and(|extension| extensions.contains(&extension))
                    }
                    None => true,
                };
                assert_eq!(
                    super::extension_is_allowed(&action.id, extension),
                    allowed,
                    "extension {extension:?} for {}",
                    action.id
                );
            }
        }
    }
}
