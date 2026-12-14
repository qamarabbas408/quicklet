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

struct InputSpec {
    kind: Option<&'static str>,
    filter_label: Option<&'static str>,
    filter_extensions: &'static [&'static str],
}

struct ActionSpec {
    id: &'static str,
    category: &'static str,
    label: &'static str,
    description: &'static str,
    enabled: bool,
    max_files: usize,
    input: InputSpec,
    accepts_folders: bool,
}

const NO_INPUT: InputSpec = InputSpec {
    kind: None,
    filter_label: None,
    filter_extensions: &[],
};

const CONVERT_TO_PDF_INPUT: InputSpec = InputSpec {
    kind: Some("images"),
    filter_label: Some("Images"),
    filter_extensions: &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"],
};

const IMAGE_INPUT: InputSpec = InputSpec {
    kind: Some("image"),
    filter_label: Some("Images"),
    filter_extensions: &["png", "jpg", "jpeg", "webp"],
};

const PDF_INPUT: InputSpec = InputSpec {
    kind: Some("pdf"),
    filter_label: Some("PDF documents"),
    filter_extensions: &["pdf"],
};

const ACTIONS: [ActionSpec; 18] = [
    ActionSpec {
        id: "images.convert_to_pdf",
        category: "images",
        label: "Convert to PDF",
        description: "Turn images into a PDF document",
        enabled: true,
        max_files: MAX_INPUT_FILES,
        input: CONVERT_TO_PDF_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "images.convert_format",
        category: "images",
        label: "Convert Image",
        description: "Convert between PNG, JPEG, and WebP",
        enabled: true,
        max_files: 1,
        input: IMAGE_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "images.compress",
        category: "images",
        label: "Compress Image",
        description: "Reduce file size without changing format or dimensions",
        enabled: true,
        max_files: 1,
        input: IMAGE_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "images.resize",
        category: "images",
        label: "Resize Image",
        description: "Change image dimensions with fit, crop, or stretch",
        enabled: true,
        max_files: 1,
        input: IMAGE_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "pdf.merge",
        category: "pdf",
        label: "Merge PDFs",
        description: "Combine PDF files into one document",
        enabled: true,
        max_files: MAX_INPUT_FILES,
        input: PDF_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "pdf.split",
        category: "pdf",
        label: "Split PDF",
        description: "Split into separate PDFs or custom ranges",
        enabled: true,
        max_files: 1,
        input: PDF_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "pdf.compress",
        category: "pdf",
        label: "Compress PDF",
        description: "Reduce PDF file size with lossless or image recompression",
        enabled: true,
        max_files: 1,
        input: PDF_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "pdf.extract_pages",
        category: "pdf",
        label: "Extract Pages",
        description: "Keep only selected pages in a new PDF",
        enabled: true,
        max_files: 1,
        input: PDF_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "pdf.delete_pages",
        category: "pdf",
        label: "Delete Pages",
        description: "Remove selected pages from a copy",
        enabled: true,
        max_files: 1,
        input: PDF_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "pdf.rotate_pages",
        category: "pdf",
        label: "Rotate Pages",
        description: "Preview and rotate selected pages",
        enabled: true,
        max_files: 1,
        input: PDF_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "archive.create_zip",
        category: "compress",
        label: "Create ZIP",
        description: "Create a ZIP archive from files and folders",
        enabled: true,
        max_files: 500,
        input: NO_INPUT,
        accepts_folders: true,
    },
    ActionSpec {
        id: "archive.extract",
        category: "compress",
        label: "Extract Archive",
        description: "Unpack an archive",
        enabled: false,
        max_files: MAX_INPUT_FILES,
        input: NO_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "documents.convert",
        category: "documents",
        label: "Convert format",
        description: "Convert document formats",
        enabled: false,
        max_files: MAX_INPUT_FILES,
        input: NO_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "documents.extract_text",
        category: "documents",
        label: "Extract text",
        description: "Save text from a document",
        enabled: false,
        max_files: MAX_INPUT_FILES,
        input: NO_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "tools.utilities",
        category: "tools",
        label: "Quick utilities",
        description: "More tools coming soon",
        enabled: false,
        max_files: MAX_INPUT_FILES,
        input: NO_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "settings.about",
        category: "settings",
        label: "About Quicklet",
        description: "Version and product information",
        enabled: true,
        max_files: MAX_INPUT_FILES,
        input: NO_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "settings.preferences",
        category: "settings",
        label: "Preferences",
        description: "Appearance and behavior",
        enabled: false,
        max_files: MAX_INPUT_FILES,
        input: NO_INPUT,
        accepts_folders: false,
    },
    ActionSpec {
        id: "settings.shortcuts",
        category: "settings",
        label: "Shortcuts",
        description: "Change the global shortcut",
        enabled: false,
        max_files: MAX_INPUT_FILES,
        input: NO_INPUT,
        accepts_folders: false,
    },
];

fn find_spec(action_id: &str) -> Option<&'static ActionSpec> {
    ACTIONS.iter().find(|spec| spec.id == action_id)
}

fn action_info(spec: &ActionSpec) -> ActionInfo {
    ActionInfo {
        id: spec.id.to_string(),
        label: spec.label.to_string(),
        description: spec.description.to_string(),
        enabled: spec.enabled,
        input: spec.input.kind.map(str::to_string),
    }
}

pub(crate) fn category_actions(category_id: &str) -> Vec<ActionInfo> {
    ACTIONS
        .iter()
        .filter(|spec| spec.category == category_id)
        .map(action_info)
        .collect()
}

pub(crate) fn all_actions() -> Vec<ActionInfo> {
    ACTIONS.iter().map(action_info).collect()
}

pub(crate) fn find_action(action_id: &str) -> Option<ActionInfo> {
    all_actions()
        .into_iter()
        .find(|action| action.id == action_id)
}

pub(crate) fn accepts_folders(action_id: &str) -> bool {
    find_spec(action_id).is_some_and(|spec| spec.accepts_folders)
}

pub(crate) fn max_files_for_action(action_id: &str) -> usize {
    find_spec(action_id).map_or(MAX_INPUT_FILES, |spec| spec.max_files)
}

pub(crate) fn action_input_kind(action_id: &str) -> Option<&'static str> {
    find_spec(action_id).and_then(|spec| spec.input.kind)
}

pub(crate) fn filter_for_action(
    action_id: &str,
) -> Option<(&'static str, &'static [&'static str])> {
    let spec = find_spec(action_id)?;
    action_input_kind(action_id)?;
    spec.input
        .filter_label
        .map(|label| (label, spec.input.filter_extensions))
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
