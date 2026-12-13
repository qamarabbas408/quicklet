export type InputFile = {
  id: number;
  name: string;
  extension: string | null;
  kind: string;
  size: number | null;
  isDirectory: boolean;
};

export type InputSelection = {
  actionId: string;
  files: InputFile[];
  limit: number;
  duplicates: number;
  limitSkipped: number;
  rejected: number;
  acceptsFolders: boolean;
};
