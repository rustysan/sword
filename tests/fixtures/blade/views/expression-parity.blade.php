@if($off)<b>T</b>@else<b>F</b>@endif
@if($nothing)<b>T</b>@else<b>F</b>@endif
@if($zero)<b>T</b>@else<b>F</b>@endif
@if($empty)<b>T</b>@else<b>F</b>@endif
@if($items)<b>T</b>@else<b>F</b>@endif
@if($yes)<b>T</b>@else<b>F</b>@endif
@if($text)<b>T</b>@else<b>F</b>@endif
@if($full)<b>T</b>@else<b>F</b>@endif
@if($zero == $off)<b>T</b>@else<b>F</b>@endif
@if($one < 2)<b>T</b>@else<b>F</b>@endif
@if($one >= 1)<b>T</b>@else<b>F</b>@endif
@if(false && $missing['field'])<b>T</b>@else<b>F</b>@endif
@if(true || $missing['field'])<b>T</b>@else<b>F</b>@endif
