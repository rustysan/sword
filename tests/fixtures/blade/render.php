<?php

declare(strict_types=1);

require __DIR__.'/vendor/autoload.php';

use Illuminate\Container\Container;
use Illuminate\Events\Dispatcher;
use Illuminate\Filesystem\Filesystem;
use Illuminate\View\Compilers\BladeCompiler;
use Illuminate\View\Engines\CompilerEngine;
use Illuminate\View\Engines\EngineResolver;
use Illuminate\View\Factory;
use Illuminate\View\FileViewFinder;
use Illuminate\Contracts\View\Factory as ViewFactory;

function app($abstract = null, array $parameters = []) {
    $container = Container::getInstance();
    return $abstract === null ? $container : $container->make($abstract, $parameters);
}

class FakeApp extends Container {
    public function environment(...$patterns) {
        foreach (\Illuminate\Support\Arr::flatten($patterns) as $pattern) {
            if (\Illuminate\Support\Str::is($pattern, 'staging')) { return true; }
        }
        return false;
    }
}
$container = new FakeApp();
Container::setInstance($container);
$files = new Filesystem();
$cache = __DIR__.'/cache';
if (!is_dir($cache)) { mkdir($cache, 0777, true); }
foreach (glob($cache.'/*.php') as $compiled) { unlink($compiled); }
$compiler = new BladeCompiler($files, $cache);
$compiler->component('dynamic-component', \Illuminate\View\DynamicComponent::class);
$finder = new FileViewFinder($files, [__DIR__.'/views']);
$engines = new EngineResolver();
$engines->register('blade', fn () => new CompilerEngine($compiler, $files));
$factory = new Factory($engines, $finder, new Dispatcher($container));
$factory->setContainer($container);
$container->instance(\Illuminate\Contracts\Foundation\Application::class, new class {
    public function getNamespace(): string { return 'App\\'; }
});
$container->instance('view', $factory);
$container->instance(ViewFactory::class, $factory);
$container->instance('blade.compiler', $compiler);
$container->instance('files', $files);
$container->instance('config', new \Illuminate\Config\Repository(['view' => ['compiled' => $cache]]));

function host_store(array $values) {
    return new class($values) {
        public function __construct(private array $values) {}
        public function has($key): bool { return isset($this->values[$key]); }
        public function get($key) { return $this->values[$key] ?? null; }
    };
}
function session() { return host_store(['status' => '<ok>', 'count' => 0, 'nothing' => null]); }
function context() { return host_store(['trace' => '<t-1>']); }

function auth() {
    return new class {
        public function guard($name = null) {
            return new class($name) {
                public function __construct(private $name) {}
                public function check(): bool { return $this->name === null || $this->name === 'api'; }
                public function guest(): bool { return ! $this->check(); }
            };
        }
    };
}
$container->instance(\Illuminate\Contracts\Auth\Access\Gate::class, new class {
    private function one($ability, $arguments = []): bool {
        $arguments = (array) $arguments;
        return match ($ability) {
            'create' => true,
            'purge' => false,
            'update' => ($arguments[0] ?? null) === 7,
        };
    }
    public function check($ability, $arguments = []) { return $this->one($ability, $arguments); }
    public function denies($ability, $arguments = []) { return ! $this->one($ability, $arguments); }
    public function any($abilities, $arguments = []) {
        foreach ((array) $abilities as $ability) {
            if ($this->one($ability, $arguments)) { return true; }
        }
        return false;
    }
});

$cases = [
    'host' => [],
    'access' => ['post' => ['id' => 7], 'rows' => [['id' => 7], ['id' => 8]]],
    'stacks-depth' => [],
    'stacks-page' => ['name' => '<Ada>', 'show' => false],
    'stacks-order' => [],
    'stacks-nested' => [],
    'common-directives' => ['active' => false, 'flag' => true, 'value' => 'yes', 'empty' => [], 'items' => [1,2,3,4]],
    'slot-shorthand' => ['name' => '<Ada>'],
    'switch' => ['rows' => [1, 2, 3, 'x', 5, 9], 'mode' => 'a', 'skip' => false],
    'class-style' => ['bold' => true, 'error' => false],
    'loops' => ['groups' => [['a', 'b'], []]],
    'bags' => ['errors' => (new \Illuminate\Support\ViewErrorBag())->put('default', new \Illuminate\Support\MessageBag(['email' => ['<register>']]))->put('login', new \Illuminate\Support\MessageBag(['email' => ['<login>']]))],
    'page' => ['customer' => '<Ada>', 'title' => 'Caller title', 'level' => 'urgent'],
    'defaults' => [],
    'overrides' => ['level' => 'warning'],
    'attributes' => ['id' => 'caller"<&'],
    'includes' => ['title' => '<T>', 'name' => '<N>', 'on' => true, 'rows' => ['x' => 'one', 'y' => '<two>'], 'list' => ['a', '<b>'], 'blank' => []],
    'sections' => ['name' => '<N>', 'foot' => true, 'fallback' => '<fb>'],
    'sections-plain' => ['foot' => false, 'fallback' => 'fb'],
    'stack-family' => [],
    'stack-family-page' => [],
    'fragments' => ['items' => ['<a>', 'b'], 'name' => '<N>'],
    'loops-meta' => ['rows' => [['a', 'b'], [], ['c']]],
    'aware' => [],
    'dynamic' => ['kind' => 'badge', 'who' => '<Ada>', 'tone' => 'hot', 'nested' => 'forms.field', 'kinds' => ['badge', 'forms.field']],
    'untaken' => ['show' => false],
    'layout' => ['customer' => '<Ada>'],
    'scope' => ['title' => 'Caller <title>'],
    'expression-parity' => ['off' => false, 'nothing' => null, 'zero' => 0, 'empty' => '', 'items' => [], 'yes' => true, 'text' => 'hello', 'full' => [1], 'one' => 1],
    'expression-zero-string' => ['value' => '0'],
    'expression-empty-object' => ['value' => (object) []],
    'expression-mixed-equality' => ['one' => 1, 'text' => '1', 'nothing' => null, 'off' => false],
];
foreach ($cases as $case => $data) {
    $html = $factory->make($case, $data)->render();
    file_put_contents(__DIR__.'/expected/'.$case.'.html', $html);
}

foreach (['list', 'card', 'inner', 'repeat'] as $fragment) {
    $html = $factory->make('fragments', $cases['fragments'])->fragment($fragment);
    file_put_contents(__DIR__.'/expected/fragments-'.$fragment.'.html', $html);
}
