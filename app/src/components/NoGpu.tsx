import { useEffect, useState } from "react";
import { api } from "../engine";
import { t } from "../i18n";

export function useGpuLeft(): boolean {
  const [left, setLeft] = useState(false);
  useEffect(() => {
    api.gpuLeftAlone().then((v) => setLeft(v === true), () => {});
  }, []);
  return left;
}

export function NoGpu() {
  const left = useGpuLeft();
  const [gpu, setGpu] = useState(true);
  useEffect(() => {
    api.livingGpu().then((v) => setGpu(v !== false), () => {});
  }, []);
  return gpu ? null : <p className="help warn">{t(left ? "effects.gpuLeft" : "effects.noGpu")}</p>;
}
