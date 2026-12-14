import type { ActionInfo } from "../lib/actions";

export const backendActions: ActionInfo[] = [
  {
    id: "images.convert_to_pdf",
    label: "Convert to PDF",
    description: "Turn images into a PDF document",
    enabled: true,
    input: "images",
  },
  {
    id: "images.convert_format",
    label: "Convert Image",
    description: "Convert between PNG, JPEG, and WebP",
    enabled: true,
    input: "image",
  },
  {
    id: "images.compress",
    label: "Compress Image",
    description: "Reduce file size without changing format or dimensions",
    enabled: true,
    input: "image",
  },
  {
    id: "images.resize",
    label: "Resize Image",
    description: "Change image dimensions with fit, crop, or stretch",
    enabled: true,
    input: "image",
  },
  {
    id: "pdf.merge",
    label: "Merge PDFs",
    description: "Combine PDF files into one document",
    enabled: true,
    input: "pdf",
  },
  {
    id: "pdf.split",
    label: "Split PDF",
    description: "Split into separate PDFs or custom ranges",
    enabled: true,
    input: "pdf",
  },
  {
    id: "pdf.compress",
    label: "Compress PDF",
    description: "Reduce PDF file size with lossless or image recompression",
    enabled: true,
    input: "pdf",
  },
  {
    id: "pdf.extract_pages",
    label: "Extract Pages",
    description: "Keep only selected pages in a new PDF",
    enabled: true,
    input: "pdf",
  },
  {
    id: "pdf.delete_pages",
    label: "Delete Pages",
    description: "Remove selected pages from a copy",
    enabled: true,
    input: "pdf",
  },
  {
    id: "pdf.rotate_pages",
    label: "Rotate Pages",
    description: "Preview and rotate selected pages",
    enabled: true,
    input: "pdf",
  },
  {
    id: "archive.create_zip",
    label: "Create ZIP",
    description: "Create a ZIP archive from files and folders",
    enabled: true,
    input: null,
  },
  {
    id: "archive.extract",
    label: "Extract Archive",
    description: "Unpack an archive",
    enabled: false,
    input: null,
  },
  {
    id: "documents.convert",
    label: "Convert format",
    description: "Convert document formats",
    enabled: false,
    input: null,
  },
  {
    id: "documents.extract_text",
    label: "Extract text",
    description: "Save text from a document",
    enabled: false,
    input: null,
  },
  {
    id: "tools.utilities",
    label: "Quick utilities",
    description: "More tools coming soon",
    enabled: false,
    input: null,
  },
  {
    id: "settings.about",
    label: "About Quicklet",
    description: "Version and product information",
    enabled: true,
    input: null,
  },
  {
    id: "settings.preferences",
    label: "Preferences",
    description: "Appearance and behavior",
    enabled: false,
    input: null,
  },
  {
    id: "settings.shortcuts",
    label: "Shortcuts",
    description: "Change the global shortcut",
    enabled: false,
    input: null,
  },
];

export const enabledBackendActions = backendActions.filter(
  (action) => action.enabled,
);

export function categoryIdForAction(actionId: string): string {
  if (actionId.startsWith("images.")) return "images";
  if (actionId.startsWith("pdf.")) return "pdf";
  if (actionId.startsWith("archive.")) return "compress";
  if (actionId.startsWith("documents.")) return "documents";
  if (actionId.startsWith("tools.")) return "tools";
  return "settings";
}
