import { toast as sonnerToast } from "sonner";

/** 兼容既有 toast.success/error/message 调用;底层由 shadcn Sonner 渲染。 */
export const toast = {
  success: (message: string) => sonnerToast.success(message),
  error: (message: string) => sonnerToast.error(message),
  message: (message: string) => sonnerToast.message(message),
};
