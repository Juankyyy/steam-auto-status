import { useLayoutEffect, useRef } from 'react'

/** Animates a card between its natural heights when its display mode changes. */
export function useModeHeightTransition(manual: boolean, suspended: boolean) {
  const cardRef = useRef<HTMLDivElement>(null)
  const contentRef = useRef<HTMLDivElement>(null)
  const previousContentHeight = useRef(0)
  const previousMode = useRef(manual)
  const animation = useRef<Animation | null>(null)

  useLayoutEffect(() => {
    const content = contentRef.current
    if (!content) return

    // The inner box retains its natural height even while the card clips it.
    const observer = new ResizeObserver(() => {
      const height = content.offsetHeight
      if (height === previousContentHeight.current) return
      previousContentHeight.current = height
      animation.current?.cancel()
      animation.current = null
    })
    observer.observe(content, { box: 'border-box' })
    return () => {
      observer.disconnect()
      animation.current?.cancel()
      animation.current = null
    }
  }, [])

  useLayoutEffect(() => {
    const card = cardRef.current
    const content = contentRef.current
    if (!card || !content) return

    const changedMode = previousMode.current !== manual
    previousMode.current = manual
    const inFlightHeight = animation.current?.playState === 'running' ? card.offsetHeight : null
    animation.current?.cancel()
    animation.current = null
    const to = card.offsetHeight
    const contentHeight = content.offsetHeight
    const from = inFlightHeight ?? to - contentHeight + previousContentHeight.current
    previousContentHeight.current = contentHeight
    if (!changedMode || suspended || from === to) return
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return

    animation.current = card.animate([{ height: `${from}px` }, { height: `${to}px` }], {
      duration: 220,
      easing: 'ease-out',
    })
  }, [manual, suspended])

  return { cardRef, contentRef }
}
