import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AboutPanel } from "./AboutPanel";
import { ActionList } from "./ActionList";
import { CompressionSettings } from "./CompressionSettings";
import { FileConfirmation } from "./FileConfirmation";
import { ImageCompressionSettings } from "./ImageCompressionSettings";
import { ImageFormatSettings } from "./ImageFormatSettings";
import { ImageResizeSettings } from "./ImageResizeSettings";
import { OutputPanel } from "./OutputPanel";
import { PageSelectionSettings } from "./PageSelectionSettings";
import { RotatePreview } from "./RotatePreview";
import { SplitSettings } from "./SplitSettings";
import { QuickletMark } from "./icons";
import { RadialMenu } from "./RadialMenu";
import type {
  ActionInfo,
  CompressionPreset,
  CompressionSourceInfo,
  ConversionResult,
  ImageBackground,
  ImageCompressionSourceInfo,
  ImageFormat,
  CropAlignment,
  ImageResizeSourceInfo,
  ResizeFilter,
  ResizeMode,
  ResizePlan,
  ResizePreset,
  ImageSourceInfo,
  OperationProgress,
  OutputDirectoryInfo,
  OutputInfo,
  PageSelectionMode,
  PageSelectionPlan,
  PageSourceInfo,
  RadialAction,
  RotateSourceInfo,
  SplitMode,
  SplitPlan,
  SplitSourceInfo,
} from "../lib/actions";
import { IMAGE_BACKGROUNDS } from "../lib/actions";
import { APP_NAME, IS_TAURI } from "../lib/constants";
import { derivedHeight, derivedWidth, parseDimension, percentageDimensions } from "../lib/resize";
import type { InputSelection } from "../lib/input";

type Stage =
  | "radial"
  | "actions"
  | "about"
  | "input"
  | "review"
  | "configure"
  | "compression"
  | "image"
  | "image-compress"
  | "image-resize"
  | "pages"
  | "preview"
  | "output";

type DragState = {
  active: boolean;
  count: number;
};

export function MenuWindow() {
  const [isOpen, setIsOpen] = useState(true);
  const [stage, setStage] = useState<Stage>("radial");
  const [selectedAction, setSelectedAction] = useState<RadialAction | null>(
    null,
  );
  const [actions, setActions] = useState<ActionInfo[]>([]);
  const [actionsLoading, setActionsLoading] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [selectedOperation, setSelectedOperation] =
    useState<ActionInfo | null>(null);
  const [inputSelection, setInputSelection] = useState<InputSelection | null>(
    null,
  );
  const [outputInfo, setOutputInfo] = useState<OutputInfo | null>(null);
  const [outputError, setOutputError] = useState<string | null>(null);
  const [isChoosingOutput, setIsChoosingOutput] = useState(false);
  const [isConverting, setIsConverting] = useState(false);
  const [conversionResult, setConversionResult] =
    useState<ConversionResult | null>(null);
  const [conversionError, setConversionError] = useState<string | null>(null);
  const [resultActionError, setResultActionError] = useState<string | null>(
    null,
  );
  const [isPicking, setIsPicking] = useState(false);
  const [isInspectingSplit, setIsInspectingSplit] = useState(false);
  const [splitSource, setSplitSource] = useState<SplitSourceInfo | null>(null);
  const [splitMode, setSplitMode] = useState<SplitMode>("every");
  const [splitRanges, setSplitRanges] = useState("");
  const [splitPlan, setSplitPlan] = useState<SplitPlan | null>(null);
  const [splitPlanError, setSplitPlanError] = useState<string | null>(null);
  const [isPlanning, setIsPlanning] = useState(false);
  const [outputDirectory, setOutputDirectory] =
    useState<OutputDirectoryInfo | null>(null);
  const [isInspectingCompress, setIsInspectingCompress] = useState(false);
  const [compressSource, setCompressSource] =
    useState<CompressionSourceInfo | null>(null);
  const [compressionPreset, setCompressionPreset] =
    useState<CompressionPreset>("balanced");
  const [isInspectingImage, setIsInspectingImage] = useState(false);
  const [imageSource, setImageSource] = useState<ImageSourceInfo | null>(null);
  const [imageFormat, setImageFormat] = useState<ImageFormat | null>(null);
  const [imageQuality, setImageQuality] = useState(85);
  const [imageBackground, setImageBackground] =
    useState<ImageBackground>("white");
  const [isInspectingImageCompression, setIsInspectingImageCompression] =
    useState(false);
  const [imageCompressionSource, setImageCompressionSource] =
    useState<ImageCompressionSourceInfo | null>(null);
  const [imageCompressionQuality, setImageCompressionQuality] = useState(85);
  const [isInspectingImageResize, setIsInspectingImageResize] = useState(false);
  const [imageResizeSource, setImageResizeSource] =
    useState<ImageResizeSourceInfo | null>(null);
  const [imageResizeMode, setImageResizeMode] = useState<ResizeMode>("fit");
  const [imageResizeFilter, setImageResizeFilter] =
    useState<ResizeFilter>("lanczos3");
  const [imageResizeWidth, setImageResizeWidth] = useState("");
  const [imageResizeHeight, setImageResizeHeight] = useState("");
  const [imageResizeKeepAspect, setImageResizeKeepAspect] = useState(true);
  const [imageResizeCropAlignment, setImageResizeCropAlignment] =
    useState<CropAlignment>("center");
  const [imageResizePreset, setImageResizePreset] =
    useState<ResizePreset>("custom");
  const [imageResizePlan, setImageResizePlan] = useState<ResizePlan | null>(null);
  const [imageResizePlanError, setImageResizePlanError] = useState<string | null>(
    null,
  );
  const [isPlanningResize, setIsPlanningResize] = useState(false);
  const [isInspectingPages, setIsInspectingPages] = useState(false);
  const [pageSource, setPageSource] = useState<PageSourceInfo | null>(null);
  const [pageSelection, setPageSelection] = useState("");
  const [pagePlan, setPagePlan] = useState<PageSelectionPlan | null>(null);
  const [pagePlanError, setPagePlanError] = useState<string | null>(null);
  const [isPlanningPages, setIsPlanningPages] = useState(false);
  const [isInspectingRotate, setIsInspectingRotate] = useState(false);
  const [rotateSource, setRotateSource] = useState<RotateSourceInfo | null>(null);
  const [rotateSelectedPages, setRotateSelectedPages] = useState<Set<number>>(
    new Set(),
  );
  const [rotateTurns, setRotateTurns] = useState<Record<number, number>>({});
  const [pickerError, setPickerError] = useState<string | null>(null);
  const [isDropMode, setIsDropMode] = useState(false);
  const [isDragActive, setIsDragActive] = useState(false);
  const [dragCount, setDragCount] = useState(0);
  const [operationProgress, setOperationProgress] =
    useState<OperationProgress | null>(null);
  const [isCancellingOperation, setIsCancellingOperation] = useState(false);

  const resetSession = useCallback(() => {
    setStage("radial");
    setSelectedAction(null);
    setActions([]);
    setActionsLoading(false);
    setActionError(null);
    setSelectedOperation(null);
    setInputSelection(null);
    setOutputInfo(null);
    setOutputError(null);
    setIsChoosingOutput(false);
    setIsConverting(false);
    setConversionResult(null);
    setConversionError(null);
    setResultActionError(null);
    setPickerError(null);
    setIsPicking(false);
    setIsInspectingSplit(false);
    setSplitSource(null);
    setSplitMode("every");
    setSplitRanges("");
    setSplitPlan(null);
    setSplitPlanError(null);
    setIsPlanning(false);
    setOutputDirectory(null);
    setIsInspectingCompress(false);
    setCompressSource(null);
    setCompressionPreset("balanced");
    setIsInspectingImage(false);
    setImageSource(null);
    setImageFormat(null);
    setImageQuality(85);
    setImageBackground("white");
    setIsInspectingImageCompression(false);
    setImageCompressionSource(null);
    setImageCompressionQuality(85);
    setIsInspectingImageResize(false);
    setImageResizeSource(null);
    setImageResizeMode("fit");
    setImageResizeFilter("lanczos3");
    setImageResizeWidth("");
    setImageResizeHeight("");
    setImageResizeKeepAspect(true);
    setImageResizeCropAlignment("center");
    setImageResizePreset("custom");
    setImageResizePlan(null);
    setImageResizePlanError(null);
    setIsPlanningResize(false);
    setIsInspectingPages(false);
    setPageSource(null);
    setPageSelection("");
    setPagePlan(null);
    setPagePlanError(null);
    setIsPlanningPages(false);
    setIsInspectingRotate(false);
    setRotateSource(null);
    setRotateSelectedPages(new Set());
    setRotateTurns({});
    setIsDropMode(false);
    setIsDragActive(false);
    setDragCount(0);
    setOperationProgress(null);
    setIsCancellingOperation(false);
  }, []);

  const dismiss = useCallback(() => {
    if (isConverting) return;

    resetSession();

    if (IS_TAURI) {
      void invoke("dismiss_menu").catch(() => setIsOpen(false));
      return;
    }

    setIsOpen(false);
  }, [isConverting, resetSession]);

  const keepMenuAlive = useCallback(() => {
    if (!IS_TAURI) return;
    void invoke("keep_menu_alive").catch(() => {});
  }, []);

  useEffect(() => {
    if (!IS_TAURI) return;

    let disposed = false;
    let unlisten: (() => void) | undefined;

    void listen("menu-opened", () => {
      resetSession();
      setIsOpen(true);
    }).then((stopListening) => {
      if (disposed) {
        stopListening();
      } else {
        unlisten = stopListening;
      }
    });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [resetSession]);

  useEffect(() => {
    if (!IS_TAURI) return;

    let disposed = false;
    const unlisteners: Array<() => void> = [];

    const track = (listener: Promise<() => void>) => {
      void listener.then((stopListening) => {
        if (disposed) {
          stopListening();
        } else {
          unlisteners.push(stopListening);
        }
      });
    };

    track(
      listen<InputSelection>("input-updated", (event) => {
        setInputSelection(event.payload);
        setOutputInfo(null);
        setOutputDirectory(null);
        setCompressSource(null);
        setPageSource(null);
        setPagePlan(null);
        setRotateSource(null);
        setRotateSelectedPages(new Set());
        setRotateTurns({});
        setConversionResult(null);
        setStage("input");
        setIsDropMode(false);
        setIsDragActive(false);
        setDragCount(0);
        setIsPicking(false);
        setPickerError(null);
      }),
    );

    track(
      listen<DragState>("input-drag", (event) => {
        setIsDragActive(event.payload.active);
        setDragCount(event.payload.count);
      }),
    );

    track(
      listen<OperationProgress>("operation-progress", (event) => {
        setOperationProgress(event.payload);
      }),
    );

    return () => {
      disposed = true;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, []);

  useEffect(() => {
    if (!IS_TAURI || !isOpen) return;

    void invoke<OperationProgress | null>("get_operation_progress")
      .then((progress) => setOperationProgress(progress ?? null))
      .catch(() => setOperationProgress(null));
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        dismiss();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, dismiss]);

  const beginSplitSetup = useCallback(async () => {
    if (isInspectingSplit) return;

    setIsInspectingSplit(true);
    setPickerError(null);
    setSplitPlan(null);
    setSplitPlanError(null);

    try {
      const before = await invoke<InputSelection>("get_input");
      const source = await invoke<SplitSourceInfo>("inspect_split_source");
      const after = await invoke<InputSelection>("get_input");

      if (
        after.files.length !== 1 ||
        before.files[0]?.id !== after.files[0]?.id
      ) {
        setInputSelection(after);
        setStage("input");
        return;
      }

      setSplitSource(source);
      setSplitMode("every");
      setSplitRanges("");
      setOutputDirectory(null);
      setConversionResult(null);
      setConversionError(null);
      setResultActionError(null);
      setStage("configure");
    } catch (error) {
      setPickerError(String(error));
    } finally {
      setIsInspectingSplit(false);
    }
  }, [isInspectingSplit]);

  const beginCompressionSetup = useCallback(async () => {
    if (isInspectingCompress) return;

    setIsInspectingCompress(true);
    setPickerError(null);
    setCompressSource(null);

    try {
      const before = await invoke<InputSelection>("get_input");
      const source = await invoke<CompressionSourceInfo>(
        "inspect_compress_source",
      );
      const after = await invoke<InputSelection>("get_input");

      if (
        after.files.length !== 1 ||
        before.files[0]?.id !== after.files[0]?.id
      ) {
        setInputSelection(after);
        setStage("input");
        return;
      }

      setCompressSource(source);
      setCompressionPreset("balanced");
      setOutputInfo(null);
      setOutputError(null);
      setConversionResult(null);
      setConversionError(null);
      setResultActionError(null);
      setStage("compression");
    } catch (error) {
      setPickerError(String(error));
    } finally {
      setIsInspectingCompress(false);
    }
  }, [isInspectingCompress]);

  const beginImageSetup = useCallback(async () => {
    if (isInspectingImage) return;

    setIsInspectingImage(true);
    setPickerError(null);
    setImageSource(null);

    try {
      const before = await invoke<InputSelection>("get_input");
      const source = await invoke<ImageSourceInfo>("inspect_image_source");
      const after = await invoke<InputSelection>("get_input");

      if (
        after.files.length !== 1 ||
        before.files[0]?.id !== after.files[0]?.id
      ) {
        setInputSelection(after);
        setStage("input");
        return;
      }

      setImageSource(source);
      setImageFormat(null);
      setImageQuality(source.defaultJpegQuality);
      setImageBackground("white");
      setOutputInfo(null);
      setOutputError(null);
      setConversionResult(null);
      setConversionError(null);
      setResultActionError(null);
      setStage("image");
    } catch (error) {
      setPickerError(String(error));
    } finally {
      setIsInspectingImage(false);
    }
  }, [isInspectingImage]);

  const beginImageCompressionSetup = useCallback(async () => {
    if (isInspectingImageCompression) return;

    setIsInspectingImageCompression(true);
    setPickerError(null);
    setImageCompressionSource(null);

    try {
      const before = await invoke<InputSelection>("get_input");
      const source = await invoke<ImageCompressionSourceInfo>(
        "inspect_image_compression_source",
      );
      const after = await invoke<InputSelection>("get_input");

      if (
        after.files.length !== 1 ||
        before.files[0]?.id !== after.files[0]?.id
      ) {
        setInputSelection(after);
        setStage("input");
        return;
      }

      setImageCompressionSource(source);
      setImageCompressionQuality(source.defaultJpegQuality);
      setOutputInfo(null);
      setOutputError(null);
      setConversionResult(null);
      setConversionError(null);
      setResultActionError(null);
      setStage("image-compress");
    } catch (error) {
      setPickerError(String(error));
    } finally {
      setIsInspectingImageCompression(false);
    }
  }, [isInspectingImageCompression]);

  const beginImageResizeSetup = useCallback(async () => {
    if (isInspectingImageResize) return;

    setIsInspectingImageResize(true);
    setPickerError(null);
    setImageResizeSource(null);
    setImageResizePlan(null);
    setImageResizePlanError(null);

    try {
      const before = await invoke<InputSelection>("get_input");
      const source = await invoke<ImageResizeSourceInfo>(
        "inspect_image_resize_source",
      );
      const after = await invoke<InputSelection>("get_input");

      if (
        after.files.length !== 1 ||
        before.files[0]?.id !== after.files[0]?.id
      ) {
        setInputSelection(after);
        setStage("input");
        return;
      }

      setImageResizeSource(source);
      setImageResizeMode("fit");
      setImageResizeFilter("lanczos3");
      setImageResizeWidth(String(source.effectiveWidth));
      setImageResizeHeight(String(source.effectiveHeight));
      setImageResizeKeepAspect(true);
      setImageResizeCropAlignment("center");
      setImageResizePreset("custom");
      setImageResizePlan(null);
      setImageResizePlanError(null);
      setOutputInfo(null);
      setOutputError(null);
      setConversionResult(null);
      setConversionError(null);
      setResultActionError(null);
      setStage("image-resize");
    } catch (error) {
      setPickerError(String(error));
    } finally {
      setIsInspectingImageResize(false);
    }
  }, [isInspectingImageResize]);

  useEffect(() => {
    if (stage !== "image-resize" || imageResizeSource === null) return;

    const width = parseDimension(imageResizeWidth);
    const height = parseDimension(imageResizeHeight);
    const invalidWidth =
      imageResizeWidth.trim() !== "" && width === null;
    const invalidHeight =
      imageResizeHeight.trim() !== "" && height === null;
    if (invalidWidth || invalidHeight) {
      setImageResizePlan(null);
      setImageResizePlanError("Enter positive whole-number dimensions.");
      setIsPlanningResize(false);
      return;
    }

    let disposed = false;
    setIsPlanningResize(true);
    setImageResizePlanError(null);
    const timer = window.setTimeout(() => {
      void invoke<ResizePlan>("plan_image_resize", {
        options: {
          mode: imageResizeMode,
          filter: imageResizeFilter,
          width,
          height,
          keepAspect: imageResizeKeepAspect,
          cropAlignment: imageResizeCropAlignment,
        },
      })
        .then((plan) => {
          if (disposed) return;
          setImageResizePlan(plan);
          setImageResizePlanError(null);
        })
        .catch((error) => {
          if (disposed) return;
          setImageResizePlan(null);
          setImageResizePlanError(String(error));
        })
        .finally(() => {
          if (!disposed) setIsPlanningResize(false);
        });
    }, 180);

    return () => {
      disposed = true;
      window.clearTimeout(timer);
    };
  }, [
    stage,
    imageResizeSource,
    imageResizeMode,
    imageResizeFilter,
    imageResizeWidth,
    imageResizeHeight,
    imageResizeKeepAspect,
    imageResizeCropAlignment,
  ]);

  const updateResizeWidth = (value: string) => {
    setImageResizePreset("custom");
    setImageResizeWidth(value);
    const width = parseDimension(value);
    if (imageResizeSource && imageResizeKeepAspect && width !== null) {
      setImageResizeHeight(
        String(
          derivedHeight(
            imageResizeSource.effectiveWidth,
            imageResizeSource.effectiveHeight,
            width,
          ),
        ),
      );
    }
  };

  const updateResizeHeight = (value: string) => {
    setImageResizePreset("custom");
    setImageResizeHeight(value);
    const height = parseDimension(value);
    if (imageResizeSource && imageResizeKeepAspect && height !== null) {
      setImageResizeWidth(
        String(
          derivedWidth(
            imageResizeSource.effectiveWidth,
            imageResizeSource.effectiveHeight,
            height,
          ),
        ),
      );
    }
  };

  const updateResizeKeepAspect = (keepAspect: boolean) => {
    setImageResizeKeepAspect(keepAspect);
    if (!keepAspect || !imageResizeSource) return;
    const width = parseDimension(imageResizeWidth);
    const height = parseDimension(imageResizeHeight);
    if (width !== null) {
      setImageResizeHeight(
        String(
          derivedHeight(
            imageResizeSource.effectiveWidth,
            imageResizeSource.effectiveHeight,
            width,
          ),
        ),
      );
    } else if (height !== null) {
      setImageResizeWidth(
        String(
          derivedWidth(
            imageResizeSource.effectiveWidth,
            imageResizeSource.effectiveHeight,
            height,
          ),
        ),
      );
    }
  };

  const updateResizePreset = (preset: ResizePreset) => {
    setImageResizePreset(preset);
    if (preset === "custom" || !imageResizeSource) return;
    const dimensions = percentageDimensions(
      imageResizeSource.effectiveWidth,
      imageResizeSource.effectiveHeight,
      Number(preset),
    );
    setImageResizeWidth(String(dimensions.width));
    setImageResizeHeight(String(dimensions.height));
  };

  const updateResizeMode = (mode: ResizeMode) => {
    setImageResizeMode(mode);
    if (mode === "stretch") {
      setImageResizeKeepAspect(false);
    }
  };

  const beginPageSelectionSetup = useCallback(async () => {
    if (isInspectingPages) return;

    setIsInspectingPages(true);
    setPickerError(null);
    setPageSource(null);
    setPagePlan(null);
    setPagePlanError(null);

    try {
      const before = await invoke<InputSelection>("get_input");
      const source = await invoke<PageSourceInfo>("inspect_page_source");
      const after = await invoke<InputSelection>("get_input");

      if (
        after.files.length !== 1 ||
        before.files[0]?.id !== after.files[0]?.id
      ) {
        setInputSelection(after);
        setStage("input");
        return;
      }

      setPageSource(source);
      setPageSelection("");
      setOutputInfo(null);
      setOutputError(null);
      setConversionResult(null);
      setConversionError(null);
      setResultActionError(null);
      setStage("pages");
    } catch (error) {
      setPickerError(String(error));
    } finally {
      setIsInspectingPages(false);
    }
  }, [isInspectingPages]);

  useEffect(() => {
    if (stage !== "pages" || pageSource === null) return;
    if (pageSelection.trim() === "") {
      setPagePlan(null);
      setPagePlanError(null);
      setIsPlanningPages(false);
      return;
    }

    let disposed = false;
    setIsPlanningPages(true);

    const timer = window.setTimeout(() => {
      void invoke<PageSelectionPlan>("plan_page_selection", {
        pageCount: pageSource.pages,
        selection: pageSelection,
      })
        .then((plan) => {
          if (disposed) return;
          setPagePlan(plan);
          setPagePlanError(null);
        })
        .catch((error) => {
          if (disposed) return;
          setPagePlan(null);
          setPagePlanError(String(error));
        })
        .finally(() => {
          if (!disposed) setIsPlanningPages(false);
        });
    }, 180);

    return () => {
      disposed = true;
      window.clearTimeout(timer);
    };
  }, [stage, pageSource, pageSelection]);

  const beginRotateSetup = useCallback(async () => {
    if (isInspectingRotate) return;

    setIsInspectingRotate(true);
    setPickerError(null);
    setRotateSource(null);
    setRotateSelectedPages(new Set());
    setRotateTurns({});

    try {
      const before = await invoke<InputSelection>("get_input");
      const source = await invoke<RotateSourceInfo>("inspect_rotate_source");
      const after = await invoke<InputSelection>("get_input");

      if (
        after.files.length !== 1 ||
        before.files[0]?.id !== after.files[0]?.id
      ) {
        setInputSelection(after);
        setStage("input");
        return;
      }

      setRotateSource(source);
      setRotateSelectedPages(new Set());
      setRotateTurns({});
      setOutputInfo(null);
      setOutputError(null);
      setConversionResult(null);
      setConversionError(null);
      setResultActionError(null);
      setStage("preview");
    } catch (error) {
      setPickerError(String(error));
    } finally {
      setIsInspectingRotate(false);
    }
  }, [isInspectingRotate]);

  const toggleRotatePage = (page: number) => {
    setRotateSelectedPages((current) => {
      const next = new Set(current);
      if (next.has(page)) next.delete(page);
      else next.add(page);
      return next;
    });
  };

  const rotateSelectedPagesNow = () => {
    if (rotateSelectedPages.size === 0) return;
    setRotateTurns((current) => {
      const next = { ...current };
      for (const page of rotateSelectedPages) {
        const turns = ((current[page] ?? 0) + 1) % 4;
        if (turns === 0) delete next[page];
        else next[page] = turns;
      }
      return next;
    });
    setOutputInfo(null);
    setOutputError(null);
    setConversionResult(null);
    setConversionError(null);
    setResultActionError(null);
  };

  useEffect(() => {
    if (stage !== "configure" || splitSource === null) return;

    let disposed = false;
    setIsPlanning(true);

    const timer = window.setTimeout(() => {
      void invoke<SplitPlan>("plan_split", {
        pageCount: splitSource.pages,
        mode: splitMode,
        ranges: splitMode === "ranges" ? splitRanges : "",
      })
        .then((plan) => {
          if (disposed) return;
          setSplitPlan(plan);
          setSplitPlanError(null);
        })
        .catch((error) => {
          if (disposed) return;
          setSplitPlan(null);
          setSplitPlanError(String(error));
        })
        .finally(() => {
          if (!disposed) setIsPlanning(false);
        });
    }, 180);

    return () => {
      disposed = true;
      window.clearTimeout(timer);
    };
  }, [stage, splitSource, splitMode, splitRanges]);

  const openCategory = useCallback(async (category: RadialAction) => {
    setSelectedAction(category);
    setActionError(null);

    if (!IS_TAURI) return;

    setStage("actions");
    setActionsLoading(true);

    try {
      const list = await invoke<ActionInfo[]>("get_category_actions", {
        categoryId: category.id,
      });
      setActions(list);
    } catch (error) {
      setActionError(String(error));
      setActions([]);
    } finally {
      setActionsLoading(false);
    }
  }, []);

  const chooseOperation = async (action: ActionInfo) => {
    if (action.id === "settings.about") {
      setSelectedOperation(action);
      setStage("about");
      return;
    }

    setActionError(null);
    setConversionResult(null);
    setConversionError(null);
    setResultActionError(null);
    setSplitSource(null);
    setSplitMode("every");
    setSplitRanges("");
    setSplitPlan(null);
    setSplitPlanError(null);
    setOutputDirectory(null);
    setCompressSource(null);
    setCompressionPreset("balanced");
    setPageSource(null);
    setPageSelection("");
    setPagePlan(null);
    setPagePlanError(null);
    setRotateSource(null);
    setRotateSelectedPages(new Set());
    setRotateTurns({});

    try {
      const started = await invoke<ActionInfo>("start_action", {
        actionId: action.id,
      });
      const selection = await invoke<InputSelection>("get_input");

      if (selectedOperation?.id !== started.id) {
        setOutputInfo(null);
        setOutputError(null);
      }

      setSelectedOperation(started);
      setInputSelection(selection);
      setStage("input");
    } catch (error) {
      setActionError(String(error));
    }
  };

  const openPicker = useCallback(async (append: boolean) => {
    setIsPicking(true);
    setPickerError(null);

    try {
      const selection = await invoke<InputSelection | null>("pick_input_files", {
        append,
      });

      if (selection && selection.files.length > 0) {
        setInputSelection(selection);
        setOutputInfo(null);
        setOutputDirectory(null);
        setSplitSource(null);
        setSplitPlan(null);
        setSplitPlanError(null);
        setCompressSource(null);
        setPageSource(null);
        setPageSelection("");
        setPagePlan(null);
        setPagePlanError(null);
        setRotateSource(null);
        setRotateSelectedPages(new Set());
        setRotateTurns({});
        setConversionResult(null);
        setConversionError(null);
        setResultActionError(null);
        setStage("input");
      }
    } catch (error) {
      setPickerError(String(error));
    } finally {
      setIsPicking(false);
    }
  }, []);

  const openFolderPicker = useCallback(async (append: boolean) => {
    setIsPicking(true);
    setPickerError(null);

    try {
      const selection = await invoke<InputSelection | null>("pick_input_folder", {
        append,
      });

      if (selection && selection.files.length > 0) {
        setInputSelection(selection);
        setOutputInfo(null);
        setOutputDirectory(null);
        setConversionResult(null);
        setConversionError(null);
        setResultActionError(null);
        setStage("input");
      }
    } catch (error) {
      setPickerError(String(error));
    } finally {
      setIsPicking(false);
    }
  }, []);

  const removeFile = async (id: number) => {
    try {
      const selection = await invoke<InputSelection>("remove_input_file", {
        id,
      });
      setInputSelection(selection);
      setOutputInfo(null);
      setOutputDirectory(null);
      setSplitSource(null);
      setSplitPlan(null);
      setSplitPlanError(null);
      setCompressSource(null);
      setPageSource(null);
      setPageSelection("");
      setPagePlan(null);
      setPagePlanError(null);
      setRotateSource(null);
      setRotateSelectedPages(new Set());
      setRotateTurns({});
      setConversionResult(null);
      setConversionError(null);
      setResultActionError(null);
      if (selection.files.length === 0) {
        setStage("input");
      }
    } catch (error) {
      setPickerError(String(error));
    }
  };

  const reorderFiles = async (ids: number[]) => {
    try {
      const selection = await invoke<InputSelection>("reorder_input", { ids });
      setInputSelection(selection);
      setConversionResult(null);
      setConversionError(null);
      setResultActionError(null);
    } catch (error) {
      setPickerError(String(error));
    }
  };

  const clearAll = async () => {
    try {
      await invoke("clear_input");
      const selection = await invoke<InputSelection>("get_input");
      setInputSelection(selection);
      setOutputInfo(null);
      setOutputDirectory(null);
      setSplitSource(null);
      setSplitPlan(null);
      setSplitPlanError(null);
      setCompressSource(null);
      setPageSource(null);
      setPageSelection("");
      setPagePlan(null);
      setPagePlanError(null);
      setRotateSource(null);
      setRotateSelectedPages(new Set());
      setRotateTurns({});
      setOutputError(null);
      setConversionResult(null);
      setConversionError(null);
      setResultActionError(null);
      setStage("input");
    } catch (error) {
      setPickerError(String(error));
    }
  };

  const chooseOutput = async () => {
    setIsChoosingOutput(true);
    setOutputError(null);
    setConversionResult(null);
    setConversionError(null);
    setResultActionError(null);

    try {
      if (selectedOperation?.id === "pdf.split") {
        const info = await invoke<OutputDirectoryInfo | null>(
          "choose_output_directory",
        );
        if (info) {
          setOutputDirectory(info);
        }
      } else {
        const info = await invoke<OutputInfo | null>("choose_output", {
          preset:
            selectedOperation?.id === "pdf.compress"
              ? compressionPreset
              : null,
          format:
            selectedOperation?.id === "images.convert_format"
              ? imageFormat
              : null,
        });
        if (info) {
          setOutputInfo(info);
        }
      }
    } catch (error) {
      setOutputError(String(error));
    } finally {
      setIsChoosingOutput(false);
    }
  };

  const convert = async () => {
    if (isConverting) return;

    setIsConverting(true);
    setConversionError(null);
    setConversionResult(null);
    setResultActionError(null);
    setOperationProgress(null);

    try {
      let result: ConversionResult;
      if (selectedOperation?.id === "pdf.split") {
        result = await invoke<ConversionResult>("split_pdf", {
          mode: splitMode,
          ranges: splitMode === "ranges" ? splitRanges : "",
        });
      } else if (selectedOperation?.id === "pdf.compress") {
        result = await invoke<ConversionResult>("compress_pdf", {
          preset: compressionPreset,
        });
      } else if (selectedOperation?.id === "images.convert_format") {
        const isJpeg = imageFormat === "jpeg";
        result = await invoke<ConversionResult>("convert_image", {
          format: imageFormat,
          quality: isJpeg ? imageQuality : null,
          background: isJpeg ? IMAGE_BACKGROUNDS[imageBackground].hex : null,
        });
      } else if (selectedOperation?.id === "images.compress") {
        const isJpeg = imageCompressionSource?.format === "jpeg";
        result = await invoke<ConversionResult>("compress_image", {
          quality: isJpeg ? imageCompressionQuality : null,
        });
      } else if (selectedOperation?.id === "archive.create_zip") {
        result = await invoke<ConversionResult>("create_zip");
      } else if (selectedOperation?.id === "images.resize") {
        result = await invoke<ConversionResult>("resize_image", {
          options: {
            mode: imageResizeMode,
            filter: imageResizeFilter,
            width: parseDimension(imageResizeWidth),
            height: parseDimension(imageResizeHeight),
            keepAspect: imageResizeKeepAspect,
            cropAlignment: imageResizeCropAlignment,
          },
        });
      } else if (selectedOperation?.id === "pdf.rotate_pages") {
        const changes = Object.entries(rotateTurns).map(([page, turns]) => ({
          page: Number(page),
          turns,
        }));
        result = await invoke<ConversionResult>("rotate_pages", {
          rotations: changes,
        });
      } else if (
        selectedOperation?.id === "pdf.extract_pages" ||
        selectedOperation?.id === "pdf.delete_pages"
      ) {
        result = await invoke<ConversionResult>(
          selectedOperation.id === "pdf.extract_pages"
            ? "extract_pages"
            : "delete_pages",
          { selection: pageSelection },
        );
      } else {
        const command =
          selectedOperation?.id === "pdf.merge"
            ? "merge_pdfs"
            : "convert_to_pdf";
        result = await invoke<ConversionResult>(command);
      }
      setConversionResult(result);
    } catch (error) {
      const message = String(error);
      if (message.toLowerCase().includes("cancelled")) {
        setConversionError(null);
      } else {
        setConversionError(message);
      }
    } finally {
      setIsConverting(false);
      setIsCancellingOperation(false);
    }
  };

  const cancelCurrentOperation = async () => {
    if (isCancellingOperation || !operationProgress || operationProgress.status !== "running") {
      return;
    }

    setIsCancellingOperation(true);
    try {
      await invoke("cancel_operation", { operationId: operationProgress.operationId });
    } catch (error) {
      setIsCancellingOperation(false);
      setConversionError(String(error));
    }
  };

  useEffect(() => {
    if (!operationProgress || operationProgress.status === "running") return;
    setIsCancellingOperation(false);
  }, [operationProgress]);

  const runResultAction = async (
    command: "reveal_output" | "open_output" | "open_output_directory",
  ) => {
    setResultActionError(null);

    try {
      await invoke(command);
    } catch (error) {
      setResultActionError(String(error));
    }
  };

  const backToReview = () => {
    if (isConverting) return;
    setConversionResult(null);
    setConversionError(null);
    setResultActionError(null);
    if (selectedOperation?.id === "pdf.split") {
      setStage("configure");
    } else if (selectedOperation?.id === "pdf.compress") {
      setStage("compression");
    } else if (selectedOperation?.id === "images.convert_format") {
      setStage("image");
    } else if (selectedOperation?.id === "images.compress") {
      setStage("image-compress");
    } else if (selectedOperation?.id === "images.resize") {
      setStage("image-resize");
    } else if (selectedOperation?.id === "archive.create_zip") {
      setStage("input");
    } else if (selectedOperation?.id === "pdf.rotate_pages") {
      setOutputInfo(null);
      setOutputError(null);
      setStage("preview");
    } else if (
      selectedOperation?.id === "pdf.extract_pages" ||
      selectedOperation?.id === "pdf.delete_pages"
    ) {
      setOutputInfo(null);
      setOutputError(null);
      setStage("pages");
    } else {
      setStage("review");
    }
  };

  const enterDropMode = async () => {
    if (!IS_TAURI) return;

    setIsDropMode(true);
    setIsDragActive(false);
    setDragCount(0);
    setPickerError(null);

    try {
      await invoke("set_drop_mode", { active: true });
    } catch (error) {
      setIsDropMode(false);
      setPickerError(String(error));
    }
  };

  const cancelDropMode = () => {
    setIsDropMode(false);
    setIsDragActive(false);
    setDragCount(0);

    if (IS_TAURI) {
      void invoke("set_drop_mode", { active: false }).catch(() => {});
    }
  };

  const backToLauncher = () => {
    setStage("radial");
    setSelectedAction(null);
    setActionError(null);
  };

  const backToActions = () => {
    setStage("actions");
    setActionError(null);
  };

  const reopen = () => {
    resetSession();
    setIsOpen(true);
  };

  const showAbout =
    stage === "about" && selectedOperation?.id === "settings.about";
  const showActions = stage === "actions" && selectedAction !== null;
  const showInput =
    stage === "input" && selectedOperation !== null && inputSelection !== null;
  const showReview =
    stage === "review" && selectedOperation !== null && inputSelection !== null;
  const showConfigure =
    stage === "configure" &&
    selectedOperation !== null &&
    splitSource !== null &&
    inputSelection !== null;
  const showCompression =
    stage === "compression" &&
    selectedOperation !== null &&
    compressSource !== null &&
    inputSelection !== null;
  const showPages =
    stage === "pages" &&
    selectedOperation !== null &&
    pageSource !== null &&
    inputSelection !== null;
  const showPreview =
    stage === "preview" &&
    selectedOperation !== null &&
    rotateSource !== null &&
    inputSelection !== null;
  const showImage =
    stage === "image" && selectedOperation !== null && imageSource !== null;
  const showImageCompression =
    stage === "image-compress" &&
    selectedOperation !== null &&
    imageCompressionSource !== null;
  const showImageResize =
    stage === "image-resize" &&
    selectedOperation !== null &&
    imageResizeSource !== null;
  const showOutput =
    stage === "output" && selectedOperation !== null && inputSelection !== null;
  const isSplit = selectedOperation?.id === "pdf.split";
  const isMerge = selectedOperation?.id === "pdf.merge";
  const isCompress = selectedOperation?.id === "pdf.compress";
  const isImageConvert = selectedOperation?.id === "images.convert_format";
  const isImageCompress = selectedOperation?.id === "images.compress";
  const isImageResize = selectedOperation?.id === "images.resize";
  const isArchiveCreate = selectedOperation?.id === "archive.create_zip";
  const isExtractPages = selectedOperation?.id === "pdf.extract_pages";
  const isDeletePages = selectedOperation?.id === "pdf.delete_pages";
  const isRotate = selectedOperation?.id === "pdf.rotate_pages";
  const isPageSelection = isExtractPages || isDeletePages;
  const pageSelectionMode: PageSelectionMode | null = isExtractPages
    ? "extract"
    : isDeletePages
      ? "delete"
      : null;
  const minFiles =
    isSplit || isCompress || isPageSelection || isRotate ? 1 : isMerge ? 2 : 1;
  const fileNoun =
    isSplit || isCompress || isPageSelection || isRotate
      ? "PDF"
      : isMerge
        ? "PDFs"
        : isImageConvert
          ? "image"
          : isImageCompress
            ? "image"
            : isImageResize
              ? "image"
              : isArchiveCreate
                ? "item"
                : "images";
  const continueLabel = isImageConvert
    ? "Choose format"
    : isImageCompress
      ? "Compression settings"
      : isImageResize
        ? "Resize settings"
        : isArchiveCreate
          ? "Choose destination"
          : isSplit
    ? "Configure split"
    : isCompress
      ? "Choose preset"
      : isPageSelection
        ? "Choose pages"
        : isRotate
          ? "Preview pages"
          : undefined;

  return (
    <main
      className="app-shell"
      onPointerDown={keepMenuAlive}
      onPointerMove={keepMenuAlive}
    >
      {showAbout ? (
        <AboutPanel onBack={backToActions} onDismiss={dismiss} />
      ) : showActions ? (
        <ActionList
          category={selectedAction}
          actions={actions}
          loading={actionsLoading}
          error={actionError}
          onSelect={(action) => void chooseOperation(action)}
          onBack={backToLauncher}
          onDismiss={dismiss}
        />
      ) : showInput ? (
        <FileConfirmation
          selection={inputSelection}
          actionLabel={selectedOperation.label}
          categoryIcon={selectedAction?.icon}
          mode="input"
          minFiles={minFiles}
          fileNoun={fileNoun}
          continueLabel={continueLabel}
          isContinuing={
            isSplit
              ? isInspectingSplit
              : isCompress
                ? isInspectingCompress
                : isPageSelection
                  ? isInspectingPages
                  : isRotate
                    ? isInspectingRotate
                    : isImageConvert
                      ? isInspectingImage
                      : isImageCompress
                        ? isInspectingImageCompression
                        : isImageResize
                          ? isInspectingImageResize
                          : false
          }
          isPicking={isPicking}
          isDropMode={isDropMode}
          isDragActive={isDragActive}
          dragCount={dragCount}
          error={pickerError}
          onRemove={(id) => void removeFile(id)}
          onAddMore={() => void openPicker(true)}
          onAddFolder={() => void openFolderPicker(true)}
          onReplace={() => void openPicker(false)}
          onClearAll={() => void clearAll()}
          onBack={backToActions}
          onEnterDrop={() => void enterDropMode()}
          onCancelDrop={cancelDropMode}
          onContinue={() => {
            if (isSplit) {
              void beginSplitSetup();
            } else if (isCompress) {
              void beginCompressionSetup();
            } else if (isImageConvert) {
              void beginImageSetup();
            } else if (isImageCompress) {
              void beginImageCompressionSetup();
            } else if (isImageResize) {
              void beginImageResizeSetup();
            } else if (isArchiveCreate) {
              setStage("output");
            } else if (isPageSelection) {
              void beginPageSelectionSetup();
            } else if (isRotate) {
              void beginRotateSetup();
            } else {
              setStage("review");
            }
          }}
          onReorder={(ids) => void reorderFiles(ids)}
          onDismiss={dismiss}
        />
      ) : showReview ? (
        <FileConfirmation
          selection={inputSelection}
          actionLabel={selectedOperation.label}
          categoryIcon={selectedAction?.icon}
          mode="review"
          minFiles={minFiles}
          fileNoun={fileNoun}
          isPicking={isPicking}
          isDropMode={false}
          isDragActive={false}
          dragCount={0}
          error={pickerError}
          onRemove={(id) => void removeFile(id)}
          onAddMore={() => {}}
          onAddFolder={() => {}}
          onReplace={() => {}}
          onClearAll={() => void clearAll()}
          onBack={() => setStage("input")}
          onEnterDrop={() => {}}
          onCancelDrop={cancelDropMode}
          onContinue={() => setStage("output")}
          onReorder={(ids) => void reorderFiles(ids)}
          onDismiss={dismiss}
        />
      ) : showConfigure ? (
        <SplitSettings
          source={splitSource}
          mode={splitMode}
          ranges={splitRanges}
          plan={splitPlan}
          isPlanning={isPlanning}
          error={splitPlanError}
          categoryIcon={selectedAction?.icon}
          onModeChange={(mode) => {
            setSplitMode(mode);
            setIsPlanning(true);
            setSplitPlanError(null);
          }}
          onRangesChange={(value) => {
            setSplitRanges(value);
            setIsPlanning(true);
            setSplitPlanError(null);
          }}
          onBack={() => setStage("input")}
          onContinue={() => setStage("output")}
          onDismiss={dismiss}
        />
      ) : showImage ? (
        <ImageFormatSettings
          source={imageSource}
          format={imageFormat}
          quality={imageQuality}
          background={imageBackground}
          categoryIcon={selectedAction?.icon}
          onFormatChange={(format) => {
            setImageFormat(format);
            setOutputInfo(null);
            setOutputError(null);
          }}
          onQualityChange={setImageQuality}
          onBackgroundChange={setImageBackground}
          onBack={() => setStage("input")}
          onContinue={() => setStage("output")}
          onDismiss={dismiss}
        />
      ) : showImageCompression ? (
        <ImageCompressionSettings
          source={imageCompressionSource}
          quality={imageCompressionQuality}
          categoryIcon={selectedAction?.icon}
          onQualityChange={setImageCompressionQuality}
          onBack={() => setStage("input")}
          onContinue={() => setStage("output")}
          onDismiss={dismiss}
        />
      ) : showImageResize ? (
        <ImageResizeSettings
          source={imageResizeSource}
          mode={imageResizeMode}
          filter={imageResizeFilter}
          width={imageResizeWidth}
          height={imageResizeHeight}
          keepAspect={imageResizeKeepAspect}
          cropAlignment={imageResizeCropAlignment}
          preset={imageResizePreset}
          plan={imageResizePlan}
          planError={imageResizePlanError}
          isPlanning={isPlanningResize}
          categoryIcon={selectedAction?.icon}
          onModeChange={updateResizeMode}
          onFilterChange={setImageResizeFilter}
          onWidthChange={updateResizeWidth}
          onHeightChange={updateResizeHeight}
          onKeepAspectChange={updateResizeKeepAspect}
          onPresetChange={updateResizePreset}
          onCropAlignmentChange={setImageResizeCropAlignment}
          onBack={() => setStage("input")}
          onContinue={() => setStage("output")}
          onDismiss={dismiss}
        />
      ) : showCompression ? (
        <CompressionSettings
          source={compressSource}
          preset={compressionPreset}
          categoryIcon={selectedAction?.icon}
          onPresetChange={(preset) => {
            setCompressionPreset(preset);
            setOutputInfo(null);
            setOutputError(null);
          }}
          onBack={() => setStage("input")}
          onContinue={() => setStage("output")}
          onDismiss={dismiss}
        />
      ) : showPages ? (
        <PageSelectionSettings
          source={pageSource}
          mode={pageSelectionMode ?? "extract"}
          selection={pageSelection}
          plan={pagePlan}
          isPlanning={isPlanningPages}
          error={pagePlanError}
          categoryIcon={selectedAction?.icon}
          onSelectionChange={(value) => {
            setPageSelection(value);
            setIsPlanningPages(true);
            setPagePlanError(null);
            setOutputInfo(null);
            setOutputError(null);
          }}
          onBack={() => setStage("input")}
          onContinue={() => setStage("output")}
          onDismiss={dismiss}
        />
      ) : showPreview ? (
        <RotatePreview
          source={rotateSource}
          selectedPages={rotateSelectedPages}
          rotations={rotateTurns}
          categoryIcon={selectedAction?.icon}
          onTogglePage={toggleRotatePage}
          onSelectAll={() =>
            setRotateSelectedPages(
              new Set(Array.from({ length: rotateSource.pages }, (_, i) => i + 1)),
            )
          }
          onClearSelection={() => setRotateSelectedPages(new Set())}
          onRotateSelected={rotateSelectedPagesNow}
          onBack={() => setStage("input")}
          onReview={() => setStage("output")}
          onDismiss={dismiss}
        />
      ) : showOutput ? (
        <OutputPanel
          category={selectedAction}
          actionLabel={selectedOperation.label}
          selection={inputSelection}
          output={outputInfo}
          outputDirectory={outputDirectory}
          isChoosing={isChoosingOutput}
          isConverting={isConverting}
          isMerge={isMerge}
          isSplit={isSplit}
          isCompress={isCompress}
          isImageConvert={isImageConvert}
          isImageCompress={isImageCompress}
          isImageResize={isImageResize}
          isArchiveCreate={isArchiveCreate}
          imageSource={imageSource}
          imageFormat={imageFormat}
          imageQuality={imageQuality}
          imageBackground={imageBackground}
          imageCompressionSource={imageCompressionSource}
          imageCompressionQuality={imageCompressionQuality}
          imageResizeSource={imageResizeSource}
          imageResizePlan={imageResizePlan}
          compressionPreset={compressionPreset}
          compressSource={compressSource}
          pageSelectionMode={pageSelectionMode}
          pagePlan={pagePlan}
          isRotate={isRotate}
          rotateSource={rotateSource}
          rotateTurns={rotateTurns}
          splitMode={splitMode}
          splitPlan={splitPlan}
          progress={operationProgress}
          result={conversionResult}
          error={conversionError ?? outputError}
          resultError={resultActionError}
          isCancellingOperation={isCancellingOperation}
          onChooseOutput={() => void chooseOutput()}
          onConvert={() => void convert()}
          onCancelOperation={() => void cancelCurrentOperation()}
          onReveal={() => void runResultAction("reveal_output")}
          onOpen={() => void runResultAction("open_output")}
          onOpenFolder={() => void runResultAction("open_output_directory")}
          onBack={backToReview}
          onDismiss={dismiss}
        />
      ) : isOpen ? (
        <>
          <RadialMenu
            selectedAction={selectedAction}
            onSelect={(action) => void openCategory(action)}
            onDismiss={dismiss}
          />
          {pickerError && (
            <div className="pointer-events-none absolute inset-x-0 top-4 z-10 flex justify-center px-4">
              <p
                role="alert"
                className="max-h-20 max-w-full overflow-y-auto rounded-2xl border border-red-300/20 bg-red-950/70 px-3 py-1.5 text-[11px] break-words text-red-200 backdrop-blur [overflow-wrap:anywhere]"
              >
                {pickerError}
              </p>
            </div>
          )}
        </>
      ) : (
        <div className="flex h-full items-center justify-center px-6">
          <button
            type="button"
            className="group flex items-center gap-3 rounded-full border border-white/10 bg-white/[0.06] px-5 py-3 text-sm font-medium text-white/80 shadow-2xl backdrop-blur-xl transition-colors hover:border-white/20 hover:bg-white/10 hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40"
            onClick={reopen}
          >
            <span className="flex h-8 w-8 items-center justify-center rounded-full bg-white/10">
              <QuickletMark className="h-4 w-4" />
            </span>
            <span className="flex flex-col items-start leading-tight">
              <span>Open {APP_NAME} menu</span>
              <span className="text-[11px] font-normal text-white/40">
                Browser preview
              </span>
            </span>
          </button>
        </div>
      )}
    </main>
  );
}
