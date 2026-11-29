@props([
    'at' => null,
    'format' => 'day',
])

@php
    $format = $format === 'datetime' ? 'datetime' : 'day';
    $formatted = $at instanceof \DateTimeInterface
        ? ($format === 'datetime' ? $at->format('Y-m-d H:i:s') : $at->format('D, M j, Y g:i A'))
        : null;
@endphp

@if ($formatted === null)
    {{ $slot }}
@else
    <time datetime="{{ $at->format(\DateTimeInterface::ATOM) }}" data-local-time="{{ $format }}" {{ $attributes }}>{{ $formatted }}</time>
@endif
