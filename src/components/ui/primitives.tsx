import React, { useEffect, useId, useRef } from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { clsx } from "clsx";
import { twMerge } from "tailwind-merge";
import { AlertCircle, CheckCircle2, Info, X, AlertTriangle } from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";

export function cn(...inputs: Array<string | undefined | null | false>) {
  return twMerge(clsx(inputs));
}

const buttonVariants = cva(
  "inline-flex items-center justify-center gap-1.5 rounded-full text-[13px] font-medium transition-all duration-150 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed select-none whitespace-nowrap",
  {
    variants: {
      variant: {
        primary:
          "bg-[var(--brand)] text-[var(--brand-fg)] hover:bg-[var(--brand-hover)] shadow-xs",
        dark:
          "bg-[var(--ink-solid)] text-[var(--ink-solid-fg)] hover:opacity-90 shadow-xs",
        secondary:
          "bg-[var(--bg-surface-subtle)] text-[var(--text-primary)] hover:bg-[var(--bg-surface-hover)]",
        surface:
          "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-[var(--shadow-card)] hover:shadow-[var(--shadow-card-hover)]",
        ghost:
          "bg-transparent text-[var(--text-secondary)] hover:bg-[var(--bg-surface-hover)] hover:text-[var(--text-primary)]",
        danger:
          "bg-[var(--status-danger-bg)] text-[var(--status-danger)] hover:opacity-85",
        dangerSolid:
          "bg-[var(--status-danger)] text-white hover:opacity-90",
        success:
          "bg-[var(--status-success-bg)] text-[var(--status-success)] hover:opacity-85",
      },
      size: {
        xs: "h-7 px-3 text-[11.5px]",
        sm: "h-8.5 px-3.5 text-xs",
        md: "h-9.5 px-4 text-[13px]",
        icon: "h-9 w-9 p-0",
        iconSm: "h-8 w-8 p-0",
      },
    },
    defaultVariants: {
      variant: "secondary",
      size: "md",
    },
  }
);

export interface ButtonProps
  extends React.ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {}

export const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant, size, type = "button", ...props }, ref) => (
    <button
      ref={ref}
      type={type}
      className={cn(buttonVariants({ variant, size }), className)}
      {...props}
    />
  )
);
Button.displayName = "Button";

const badgeVariants = cva(
  "inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-medium leading-tight",
  {
    variants: {
      variant: {
        neutral: "bg-[var(--bg-surface-subtle)] text-[var(--text-secondary)]",
        brand: "bg-[var(--brand-soft)] text-[var(--brand)]",
        success: "bg-[var(--status-success-bg)] text-[var(--status-success)]",
        warning: "bg-[var(--status-warning-bg)] text-[var(--status-warning)]",
        danger: "bg-[var(--status-danger-bg)] text-[var(--status-danger)]",
      },
    },
    defaultVariants: {
      variant: "neutral",
    },
  }
);

export interface BadgeProps
  extends React.HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof badgeVariants> {}

export function Badge({ className, variant, ...props }: BadgeProps) {
  return <span className={cn(badgeVariants({ variant }), className)} {...props} />;
}

export function Card({
  className,
  ...props
}: React.HTMLAttributes<HTMLElement>) {
  return (
    <article
      className={cn(
        "rounded-[22px] bg-[var(--bg-surface)] shadow-[var(--shadow-card)] transition-shadow duration-150",
        className
      )}
      {...props}
    />
  );
}

export const Input = React.forwardRef<
  HTMLInputElement,
  React.InputHTMLAttributes<HTMLInputElement>
>(({ className, ...props }, ref) => (
  <input
    ref={ref}
    className={cn(
      "h-9.5 w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-subtle)] px-3.5 text-[13px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--brand)] focus:bg-[var(--bg-surface)] focus:outline-none transition-colors",
      className
    )}
    {...props}
  />
));
Input.displayName = "Input";

export const Select = React.forwardRef<
  HTMLSelectElement,
  React.SelectHTMLAttributes<HTMLSelectElement>
>(({ className, ...props }, ref) => (
  <select
    ref={ref}
    className={cn(
      "h-9.5 w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-subtle)] px-3 text-[13px] text-[var(--text-primary)] focus:border-[var(--brand)] focus:bg-[var(--bg-surface)] focus:outline-none transition-colors",
      className
    )}
    {...props}
  />
));
Select.displayName = "Select";

export const Textarea = React.forwardRef<
  HTMLTextAreaElement,
  React.TextareaHTMLAttributes<HTMLTextAreaElement>
>(({ className, ...props }, ref) => (
  <textarea
    ref={ref}
    className={cn(
      "w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-subtle)] px-3.5 py-2.5 text-[13px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--brand)] focus:bg-[var(--bg-surface)] focus:outline-none transition-colors",
      className
    )}
    {...props}
  />
));
Textarea.displayName = "Textarea";

export interface ModalDialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  widthClass?: string;
  lightDismiss?: boolean;
  children: React.ReactNode;
  footer?: React.ReactNode;
}

export function ModalDialog({
  open,
  onClose,
  title,
  description,
  widthClass = "w-[640px]",
  lightDismiss = true,
  children,
  footer,
}: ModalDialogProps) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const titleId = useId();
  const pressedOutsideRef = useRef(false);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    if (open && !dialog.open) {
      dialog.showModal();
    } else if (!open && dialog.open) {
      dialog.close();
    }
  }, [open]);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    const handleClose = () => {
      dialog.returnValue = "";
      onClose();
    };
    dialog.addEventListener("close", handleClose);

    const supportsClosedBy = "closedBy" in HTMLDialogElement.prototype;
    const isOutside = (e: PointerEvent) => {
      const rect = dialog.getBoundingClientRect();
      return (
        e.clientX < rect.left ||
        e.clientX > rect.right ||
        e.clientY < rect.top ||
        e.clientY > rect.bottom
      );
    };

    const onPointerDown = (e: PointerEvent) => {
      if (!supportsClosedBy && lightDismiss) {
        pressedOutsideRef.current = isOutside(e);
      }
    };
    const onPointerUp = (e: PointerEvent) => {
      if (!supportsClosedBy && lightDismiss && pressedOutsideRef.current && isOutside(e)) {
        dialog.close();
      }
      pressedOutsideRef.current = false;
    };

    dialog.addEventListener("pointerdown", onPointerDown);
    dialog.addEventListener("pointerup", onPointerUp);

    return () => {
      dialog.removeEventListener("close", handleClose);
      dialog.removeEventListener("pointerdown", onPointerDown);
      dialog.removeEventListener("pointerup", onPointerUp);
    };
  }, [lightDismiss, onClose]);

  const dialogExtraAttrs = lightDismiss
    ? ({ closedby: "any" } as Record<string, string>)
    : ({ closedby: "closerequest" } as Record<string, string>);

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby={titleId}
      className={cn("baseone-dialog", widthClass)}
      {...dialogExtraAttrs}
    >
      <div className="flex items-start justify-between gap-4 border-b border-[var(--border-subtle)] px-6 py-4.5 shrink-0">
        <div>
          <h1 id={titleId} className="text-[15px] font-semibold text-[var(--text-primary)] m-0">
            {title}
          </h1>
          {description && (
            <p className="mt-0.5 text-xs text-[var(--text-muted)] m-0">{description}</p>
          )}
        </div>
        <Button
          variant="secondary"
          size="iconSm"
          aria-label="关闭弹窗"
          onClick={() => dialogRef.current?.close()}
        >
          <X className="h-4 w-4" />
        </Button>
      </div>
      <div className="baseone-scroll flex-1 overflow-y-auto px-6 py-5">{children}</div>
      {footer && (
        <div className="flex items-center justify-end gap-2.5 border-t border-[var(--border-subtle)] bg-[var(--bg-surface-subtle)] px-6 py-3.5 shrink-0">
          {footer}
        </div>
      )}
    </dialog>
  );
}

export function EmptyState({
  icon,
  title,
  description,
  action,
}: {
  icon: React.ReactNode;
  title: string;
  description: string;
  action?: React.ReactNode;
}) {
  return (
    <div className="flex flex-col items-center justify-center rounded-[20px] bg-[var(--bg-surface-subtle)] px-6 py-12 text-center">
      <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl bg-[var(--bg-surface)] text-[var(--text-muted)] shadow-[var(--shadow-card)]">
        {icon}
      </div>
      <div className="text-sm font-semibold text-[var(--text-primary)]">{title}</div>
      <p className="mt-1 max-w-sm text-xs text-[var(--text-muted)]">{description}</p>
      {action && <div className="mt-4">{action}</div>}
    </div>
  );
}

export function ToastContainer() {
  const toasts = useAppStore((s) => s.toasts);
  const dismissToast = useAppStore((s) => s.dismissToast);

  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-5 right-5 z-50 flex flex-col gap-2.5 max-w-sm pointer-events-none">
      {toasts.map((t) => {
        const icon =
          t.kind === "success" ? (
            <CheckCircle2 className="h-4 w-4 text-[var(--status-success)] shrink-0" />
          ) : t.kind === "error" ? (
            <AlertCircle className="h-4 w-4 text-[var(--status-danger)] shrink-0" />
          ) : t.kind === "warning" ? (
            <AlertTriangle className="h-4 w-4 text-[var(--status-warning)] shrink-0" />
          ) : (
            <Info className="h-4 w-4 text-[var(--brand)] shrink-0" />
          );
        return (
          <div
            key={t.id}
            className="pointer-events-auto flex items-start gap-3 rounded-2xl bg-[var(--bg-surface)] px-4 py-3 shadow-[0_12px_32px_rgba(15,23,42,0.14)] border border-[var(--border-subtle)]"
          >
            <div className="mt-0.5">{icon}</div>
            <div className="min-w-0 flex-1">
              <div className="text-[13px] font-semibold text-[var(--text-primary)]">{t.title}</div>
              {t.description && (
                <div className="mt-0.5 text-xs text-[var(--text-muted)] break-words">
                  {t.description}
                </div>
              )}
            </div>
            <button
              type="button"
              onClick={() => dismissToast(t.id)}
              aria-label="关闭提示"
              className="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer p-0.5"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
